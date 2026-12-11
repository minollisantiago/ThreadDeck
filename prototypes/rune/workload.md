## A native conversation, without a client migration

The goal is **responsiveness while work is arriving**, not just a smaller executable. This is a synthetic, repeatable workload — no model request is being made.

### What to try

1. Select a sentence while the response grows.
2. Scroll upward. New text should not pull you away.
3. Choose **Jump to latest** to resume following.
4. Switch the delivery rate, then pause and restart the replay.

### Streaming code

An unfinished fence should remain a code block while it receives more lines:

```rust
struct StreamUpdate {
    message_id: String,
    content: String,
}

fn apply_update(messages: &mut Vec<StreamUpdate>, update: StreamUpdate) {
    if let Some(message) = messages.iter_mut()
        .find(|message| message.message_id == update.message_id)
    {
        message.content = update.content;
    } else {
        messages.push(update);
    }
}
```

### Stable structure

- **Same backend:** Kimaki and OpenCode keep running where they are.
- **Separate frontend:** this is not a replacement for the Electron client.
- **Read only:** live updates never send prompts or change models.
- **Unicode:** café, naïve, 日本語, a streaming cursor → and emoji 🌱 stay intact.

> A fast token source and a fast interface are different things. Replay fixes the source so we can investigate rendering.

| Workload | Delivery | What it checks |
| --- | --- | --- |
| Slow text | 40 characters/s | Selection and follow behavior |
| Fast text | 160 characters/s | Markdown updates |
| Burst text | 2,048 characters every 250 ms | Large incremental commits |

### Another code block

```typescript
const state = new Map<string, string>()

function receive(id: string, content: string) {
  state.set(id, content)
  // Replace an edited message instead of appending a duplicate.
}

const summary = {
  mode: 'synthetic replay',
  sendsPrompts: false,
  modifiesCurrentClient: false,
}
```

**Replay complete.** The UI should now settle to idle. These controls describe input delivery, not measured GPU frame rate or model token throughput.
