# Forma's assistant proxy

`worker.js` is a Cloudflare Worker. Forma's pages send it the conversation; it adds the Groq key
and the model and passes the request to Groq. The key lives only in the Worker's secrets.

## Setting it up (once)

1. In the Cloudflare dashboard, create a Worker (for example `forma-assistant`) and replace its
   code with `worker.js` from this folder. Deploy.
2. In the Worker's settings, add a **secret** named `GROQ_API_KEY` holding a Groq API key
   (console.groq.com, API Keys). Deploy again if asked.
3. Open the Worker's address in a browser. It answers
   `{"ok":true,"service":"forma-assistant","model":"…","key":true}`. `key: false` means the secret
   is not there yet.
4. Put the address in `ASSISTANT_URL` in `crates/ui-egui/src/assistant.rs` and push: the assistant
   appears in Forma once that address is set.

## Changing things later

- Another model: a plain variable `MODEL` (any Groq model that calls tools).
- Other pages allowed to call it: `ALLOWED_ORIGINS`, comma-separated. The default is
  `https://studio.artea.ro`.
- The brake: `PER_MINUTE`, requests one address may make a minute (default 30).

The proxy answers Forma's pages only and fixes the model and the answer's size, but a request can
be copied out of a browser and repeated. Set a spending limit on the Groq account.
