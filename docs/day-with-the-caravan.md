# A day with the caravan

The tests finished at four in the morning. By breakfast the coding assistant had
left a short list of failures and a patch for the first one. At nine I needed
the desktop GPU for a larger model. I wanted the assistant to keep working.

## The night before

I had opened **Routing** from the card on the main board. The desktop and
a subscription account were on the right, under **Models**. I could see the
coding model on the desktop and the model I could use on the subscription.

In the middle column I created a pool called `work`. I added a row and dragged
its dot to the desktop model. I added a second row for the subscription model.
The order mattered. I wanted the proxy to try the desktop first.

On the left, under **Clients**, I made a client for the coding assistant.
I gave it the entry address, its own key and the model name `work`.
The first request lit up the path through the pool. In the request history
I could see which model had answered.

## A private job

My mail reader also needed a summary of the night’s messages. I gave it a
separate client key and chose a model running on a smaller machine. I blocked
the subscription account **and** the `work` pool for this client.

Why both? Blocking an account prevents the client from asking for its models
directly. A pool still has all its rows. I checked the list returned by
`GET /v1/models` with the mail reader’s key. The small machine’s model was
there. The mixed pool was gone.

## The morning switch

I let the current answer finish, then stopped the coding assembly on the
desktop and started the larger model for my research notes. The two assemblies
were independent. The coding model had no other running copy and belonged to
no on-demand group.

The assistant sent its next request to `work` as usual. The proxy passed over
the stopped model and the second row answered. The mail reader continued on
the smaller machine. I opened the pool and checked the request history before
leaving the desktop to the research job.

## Back at the desk

After lunch I stopped the research assembly and started the coding one again.
Once it was ready, the next request to `work` went to the first row. I could
see the change on the board and check the subscription’s usage for the morning.

A busy model behaves differently from a stopped one. When all its places are
taken, a request can wait in the model’s queue. The queue settings in the
Models column control how long it waits before trying a later row that is
ready. Two pools using the same model share that queue.

One last job was to remove a trial pool I had made the day before. The
confirmation listed the coding assistant among the clients that would lose
access. I cancelled, checked its model name, then deleted the trial pool.
The subscription account was still there, and so was the second row of `work`.

See [Pools](pools.md) for how the proxy picks a row and what a client key can see.
