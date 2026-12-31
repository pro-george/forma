# Forma's assistant proxy

Forma's pages send the proxy the conversation; it adds the Groq key and the model and passes the
request to Groq. The key lives only on the proxy's host, never in this repository or in the app.
There are two forms of the same proxy; use one.

- `cpanel/` runs on ordinary PHP hosting (PHP 7.4 or later, with cPanel or without).
- `worker.js` is a Cloudflare Worker.

## On PHP hosting (`cpanel/`)

1. Put `index.php`, `lib.php`, `setup.php` and an empty file named `setup-open` in a folder of the
   site, for example `public_html/forma-assistant/`.
2. Open `https://<site>/forma-assistant/setup.php`, paste a Groq API key (console.groq.com, API
   Keys) and save. The page asks Groq whether it takes the key, writes it to
   `forma-assistant-key.php` in the account's home folder (above `public_html`, so it is never
   served), removes `setup-open` and closes itself. By hand instead: copy
   `forma-assistant-key.sample.php` to the home folder under that name and put the key in it.
3. Open `https://<site>/forma-assistant/`. It answers
   `{"ok":true,"service":"forma-assistant","model":"…","key":true}`; with `?test` it also asks Groq
   whether the key works, which costs nothing.
4. Put `https://<site>/forma-assistant/index.php` in `ASSISTANT_URL` in
   `crates/ui-egui/src/assistant.rs` and push. Forma posts to that address plus `/chat`. With the
   `.htaccess` from this folder uploaded too, the shorter `https://<site>/forma-assistant` works.

Changing things later: a `settings.php` beside `index.php` that returns an array replaces any of
`model`, `origins`, `per_minute` and `per_day` (see `$settings` in `lib.php`), for example
`<?php return ['model' => 'llama-3.3-70b-versatile'];`. A new key: delete the key file, put an
empty `setup-open` back and open `setup.php` again.

## As a Cloudflare Worker (`worker.js`)

1. In the Cloudflare dashboard, create a Worker (for example `forma-assistant`) and replace its
   code with `worker.js` from this folder. Deploy.
2. In the Worker's settings, add a **secret** named `GROQ_API_KEY` holding a Groq API key. Deploy
   again if asked.
3. Open the Worker's address in a browser. It answers
   `{"ok":true,"service":"forma-assistant","model":"…","key":true}`. `key: false` means the secret
   is not there yet.
4. Put the address in `ASSISTANT_URL` and push.

Changing things later: plain variables `MODEL` (any Groq model that calls tools),
`ALLOWED_ORIGINS` (comma-separated, default `https://studio.artea.ro`) and `PER_MINUTE` (requests
one address may make a minute, default 30).

## What neither can do

The proxy answers Forma's pages only and fixes the model and the answer's size, but a request can
be copied out of a browser and repeated. Set a spending limit on the Groq account.
