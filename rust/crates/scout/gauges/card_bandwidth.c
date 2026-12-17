/* How fast one NVIDIA card and this machine's memory move bytes, each way: pinned memory of the machine copied to the card and back for a
 * few seconds, through the driver's own library (libcuda.so.1, which every NVIDIA driver installs). Nothing of CUDA's toolkit is needed where
 * it runs or where it is built, and no code runs on the card: one program serves every card a driver serves. The caravan's scout runs it for
 * the hardware page's «Замерить» (issue #109) and reads its one line of JSON. The delivery builds it beside the scout (release_ship.py).
 *
 *   card-bandwidth <PCI address> <seconds>
 *   {"ok": true, "address": "0000:01:00.0", "toCard": {"bytes": B, "seconds": S}, "fromCard": {"bytes": B, "seconds": S}}
 *   {"ok": false, "error": "..."}                                                       (and exit 1)
 *
 * Half the seconds go to each way. A card with no room for the buffer, a driver that does not answer, an address no card has: each is said
 * in words, never a figure.
 */
#include <ctype.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef int CUresult;
typedef int CUdevice;
typedef void *CUcontext;
typedef unsigned long long CUdeviceptr;

/* The bytes of one copy: past every cache, small enough for a card that is nearly full. */
#define COPY_BYTES ((size_t)256 << 20)

static struct {
    CUresult (*init)(unsigned int);
    CUresult (*count)(int *);
    CUresult (*device)(CUdevice *, int);
    CUresult (*bus_id)(char *, int, CUdevice);
    CUresult (*retain)(CUcontext *, CUdevice);
    CUresult (*release)(CUdevice);
    CUresult (*set_current)(CUcontext);
    CUresult (*alloc_host)(void **, size_t);
    CUresult (*free_host)(void *);
    CUresult (*alloc)(CUdeviceptr *, size_t);
    CUresult (*free)(CUdeviceptr);
    CUresult (*to_card)(CUdeviceptr, const void *, size_t);
    CUresult (*from_card)(void *, CUdeviceptr, size_t);
    CUresult (*words)(CUresult, const char **);
} cu;

static int refuse(const char *words, CUresult code) {
    const char *said = NULL;
    if (code && cu.words) cu.words(code, &said);
    printf("{\"ok\": false, \"error\": \"%s%s%s\"}\n", words, said ? ": " : "", said ? said : "");
    return 1;
}

static void *symbol(void *library, const char *name) {
    void *found = dlsym(library, name);
    if (!found) {
        printf("{\"ok\": false, \"error\": \"the driver's library has no %s: a driver too old\"}\n", name);
        exit(1);
    }
    return found;
}

static double now(void) {
    struct timespec at;
    clock_gettime(CLOCK_MONOTONIC, &at);
    return (double)at.tv_sec + (double)at.tv_nsec / 1e9;
}

/* "0000:01:00.0" and "00000000:01:00.0" name one card: the domain read as a number, the rest letter for letter, whatever the case. */
static int same_address(const char *one, const char *other) {
    const char *a = strchr(one, ':'), *b = strchr(other, ':');
    if (!a || !b || strtoul(one, NULL, 16) != strtoul(other, NULL, 16)) return 0;
    for (a++, b++; *a && *b; a++, b++) {
        if (tolower((unsigned char)*a) != tolower((unsigned char)*b)) return 0;
    }
    return *a == *b;
}

int main(int argc, char **argv) {
    if (argc != 3) return refuse("usage: card-bandwidth <PCI address> <seconds>", 0);
    double seconds = atof(argv[2]);
    if (!(seconds > 0 && seconds <= 60)) return refuse("seconds are from above 0 to 60", 0);
    void *library = dlopen("libcuda.so.1", RTLD_NOW);
    if (!library) return refuse("no NVIDIA driver library here (libcuda.so.1)", 0);
    cu.init = symbol(library, "cuInit");
    cu.count = symbol(library, "cuDeviceGetCount");
    cu.device = symbol(library, "cuDeviceGet");
    cu.bus_id = symbol(library, "cuDeviceGetPCIBusId");
    cu.retain = symbol(library, "cuDevicePrimaryCtxRetain");
    cu.release = symbol(library, "cuDevicePrimaryCtxRelease_v2");
    cu.set_current = symbol(library, "cuCtxSetCurrent");
    cu.alloc_host = symbol(library, "cuMemAllocHost_v2");
    cu.free_host = symbol(library, "cuMemFreeHost");
    cu.alloc = symbol(library, "cuMemAlloc_v2");
    cu.free = symbol(library, "cuMemFree_v2");
    cu.to_card = symbol(library, "cuMemcpyHtoD_v2");
    cu.from_card = symbol(library, "cuMemcpyDtoH_v2");
    cu.words = dlsym(library, "cuGetErrorString");

    CUresult code = cu.init(0);
    if (code) return refuse("the driver did not start", code);
    int cards = 0;
    if ((code = cu.count(&cards))) return refuse("the driver counts no cards", code);
    CUdevice card = -1;
    char address[32] = "";
    for (int at = 0; at < cards && card < 0; at++) {
        CUdevice each;
        if (cu.device(&each, at) || cu.bus_id(address, sizeof address, each)) continue;
        if (same_address(address, argv[1])) card = each;
    }
    if (card < 0) return refuse("no card of the driver's has that address", 0);

    CUcontext context;
    if ((code = cu.retain(&context, card)) || (code = cu.set_current(context))) return refuse("the card took no context", code);
    void *pinned = NULL;
    CUdeviceptr on_card = 0;
    if ((code = cu.alloc_host(&pinned, COPY_BYTES))) return refuse("no pinned memory for the copies", code);
    if ((code = cu.alloc(&on_card, COPY_BYTES))) {
        cu.free_host(pinned);
        cu.release(card);
        return refuse("the card has no room for a 256 MiB copy", code);
    }
    memset(pinned, 1, COPY_BYTES);
    /* One copy each way first: the first pays for setting up the way, not for the bytes. */
    if ((code = cu.to_card(on_card, pinned, COPY_BYTES)) || (code = cu.from_card(pinned, on_card, COPY_BYTES))) {
        return refuse("a copy failed", code);
    }
    double half = seconds / 2;
    unsigned long long sent = 0, back = 0;
    double started = now(), sent_took, back_took;
    do {
        if ((code = cu.to_card(on_card, pinned, COPY_BYTES))) return refuse("a copy to the card failed", code);
        sent += COPY_BYTES;
    } while (now() - started < half);
    sent_took = now() - started;
    started = now();
    do {
        if ((code = cu.from_card(pinned, on_card, COPY_BYTES))) return refuse("a copy from the card failed", code);
        back += COPY_BYTES;
    } while (now() - started < half);
    back_took = now() - started;
    cu.free(on_card);
    cu.free_host(pinned);
    cu.release(card);
    printf("{\"ok\": true, \"address\": \"%s\", \"toCard\": {\"bytes\": %llu, \"seconds\": %.4f}, \"fromCard\": {\"bytes\": %llu, \"seconds\": %.4f}}\n",
           address, sent, sent_took, back, back_took);
    return 0;
}
