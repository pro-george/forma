<?php
// The page that takes the Groq key for Forma's assistant, once: the key is typed here by its
// owner and written to a file outside the site. It works only while the file `setup-open` sits
// beside it and no key is in place; a saved key removes `setup-open`, which closes the page.
// To change the key later, put an empty `setup-open` file back and delete the old key file.

declare(strict_types=1);

require __DIR__ . '/lib.php';

header('Cache-Control: no-store');
header('X-Robots-Tag: noindex, nofollow');
header('Referrer-Policy: no-referrer');
header("Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'");

function page(int $status, string $title, string $body): void
{
    http_response_code($status);
    header('Content-Type: text/html; charset=utf-8');
    echo '<!doctype html><html lang="en"><head><meta charset="utf-8">'
        . '<meta name="viewport" content="width=device-width, initial-scale=1">'
        . '<meta name="robots" content="noindex, nofollow"><title>Forma assistant: key</title><style>'
        . 'body{margin:0;background:#fafafa;color:#0b0b0b;font:16px/1.5 system-ui,-apple-system,"Segoe UI",sans-serif}'
        . 'main{max-width:420px;margin:0 auto;padding:48px 24px}'
        . 'h1{font-size:24px;line-height:1.2;margin:0 0 12px;font-weight:600}'
        . 'p{margin:0 0 16px;color:#6e6e6e}'
        . 'label{display:block;font-size:12px;letter-spacing:.08em;text-transform:uppercase;color:#6e6e6e;margin:24px 0 8px}'
        . 'input{box-sizing:border-box;width:100%;padding:12px 16px;border:1px solid #dcdcdc;border-radius:12px;background:#fff;font:inherit;color:inherit}'
        . 'input:focus{outline:2px solid #ff3c00;outline-offset:1px;border-color:transparent}'
        . 'button{margin-top:16px;width:100%;padding:12px 16px;border:0;border-radius:999px;background:#0b0b0b;color:#fff;font:inherit;font-weight:600}'
        . '.bad{color:#b3261e}.good{color:#0b0b0b}'
        . '</style></head><body><main><h1>' . htmlspecialchars($title) . '</h1>' . $body . '</main></body></html>';
    exit;
}

$open = is_file(__DIR__ . '/setup-open');
if (groq_key() !== null) {
    page(200, 'The key is in place', '<p>Forma\'s assistant already has its Groq key, so this page is closed.</p>');
}
if (!$open) {
    page(403, 'This page is closed', '<p>Setting the key is not open right now.</p>');
}

$said = '';
if (($_SERVER['REQUEST_METHOD'] ?? 'GET') === 'POST') {
    $dir = counters();
    $who = $_SERVER['HTTP_CF_CONNECTING_IP'] ?? $_SERVER['REMOTE_ADDR'] ?? 'unknown';
    $key = trim((string) ($_POST['key'] ?? ''));
    if ($dir !== null && over($dir . '/s-' . sha1((string) $who), (string) intdiv(time(), 60), 6)) {
        $said = '<p class="bad">Too many tries. Wait a minute.</p>';
    } elseif (!preg_match('/^gsk_[A-Za-z0-9_\-]{20,200}$/', $key)) {
        $said = '<p class="bad">That does not look like a Groq key. It starts with gsk_ and has no spaces.</p>';
    } else {
        $reply = groq(GROQ_MODELS, $key, null);
        if ($reply === null) {
            $said = '<p class="bad">Groq could not be reached from this server, so the key was not saved. Try again in a minute.</p>';
        } elseif ($reply[0] !== 200) {
            $said = '<p class="bad">Groq refused this key (' . $reply[0] . '), so it was not saved. Copy it again from console.groq.com.</p>';
        } else {
            $place = key_place();
            $text = "<?php\n// The Groq key for Forma's assistant, written by setup.php on " . gmdate('Y-m-d') . ".\nreturn '" . $key . "';\n";
            $done = @file_put_contents($place, $text, LOCK_EX) !== false;
            if ($done) {
                @chmod($place, 0600);
                @unlink(__DIR__ . '/setup-open');
                $outside = strpos($place, __DIR__ . '/') !== 0;
                page(200, 'Saved', '<p class="good">Groq accepted the key and it is saved'
                    . ($outside ? ' outside the site, in the account\'s home folder' : ' beside the proxy, in a file that is never shown')
                    . '.</p><p>This page is closed now. You can close the tab.</p>');
            }
            $said = '<p class="bad">The key file could not be written on this server.</p>';
        }
    }
}

page(200, 'Groq key for Forma', '<p>Paste the Groq API key that Forma\'s assistant will use. It is checked with Groq, saved on this server outside the site, and never shown again.</p>'
    . $said
    . '<form method="post" autocomplete="off"><label for="key">Groq API key</label>'
    . '<input id="key" name="key" type="password" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" placeholder="gsk_…" required>'
    . '<button type="submit">Save the key</button></form>');
