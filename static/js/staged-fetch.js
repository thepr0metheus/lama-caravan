// "fetch new": the one rule for writing the build on Hugging Face over the copy on this disk (issue #266 brought it to /hf;
// /models has had it since the staged buttons). Two pages ask the same question and post the same endpoint, so the question and
// the post live here once — a page supplies its own words (t), its own figure formatter (bytes) and its own transport (api).
//
// The question says what is lost: the current build survives as the previous one only when the watch setting keeps it, and the
// dialog is dangerous exactly when it does not. A mis-click on "fetch new" with no previous build kept once replaced a working
// model for good, so nothing is posted before the question is answered yes.
//
// Kept as functions: pure rules without state — the pages own the state (the button, the dialog, the poller), this module only
// decides and posts what they hand it. Pinned by scripts/test_js_staged_fetch.py (check_oop_contract.py's whitelist).

/** The saved watcher report's row for a path, or null: the report keeps its files by repository, then by path. */
export function freshRowOf(fresh, path) {
  for (const repo of Object.values((fresh && fresh.repos) || {})) {
    if (repo.files && repo.files[path]) return repo.files[path];
  }
  return null;
}

/** The report's KEY for a repository's file, or null. The staged download takes the key the report files its rows under — the
 *  library-relative path — while /hf knows the file by its path inside the HF repository, and the two differ (the disk layout
 *  adds the quant's folder). The row names its file and its repository, so the key is found by them, not guessed from the path. */
export function reportKeyFor(fresh, repoId, name) {
  for (const [repoKey, repo] of Object.entries((fresh && fresh.repos) || {})) {
    for (const [key, row] of Object.entries((repo && repo.files) || {})) {
      if (row && row.name === name && (row.repo || repoKey) === repoId) return key;
    }
  }
  return null;
}

/** Before "fetch new": which file, how big the build that replaces it is, and whether the build on disk now survives. */
export function fetchQuestion(path, row, kept, t, bytes) {
  return {
    text: t("mdlStagedGetConfirm", { name: path.split("/").pop(), size: bytes(row?.remoteSize || 0) })
      + `\n\n${t(kept ? "mdlStagedGetKept" : "mdlStagedGetLost")}`,
    opts: { title: t("mdlStagedGetTitle"), confirmLabel: t("mdlStagedGet"), danger: !kept, scene: "change" },
  };
}

/** Post the staged download for one file, with the button saying it is busy until the server accepts or refuses.
 *  True once the job is accepted — from there the shared download poller shows it; false (and the button restored) on a refusal. */
export async function stagedPost(api, toast, t, endpoint, path, btn, busyKey) {
  btn.disabled = true;
  const was = btn.textContent;
  btn.textContent = t(busyKey);
  try {
    const res = await api(endpoint, { method: "POST", body: { file: path } });
    if (res && res.ok === false) throw new Error(res.error || "failed");
    return true;
  } catch (err) {
    toast(String(err.message || err));
    btn.disabled = false;
    btn.textContent = was;
    return false;
  }
}