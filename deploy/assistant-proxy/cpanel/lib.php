<?php
// What index.php (the proxy) and setup.php (the page that takes the key) share: the settings,
// where the Groq key is kept, the brake and the request to Groq. Asked for by itself, this file
// says nothing.

declare(strict_types=1);

const GROQ = 'https://api.groq.com/openai/v1/chat/completions';
const GROQ_MODELS = 'https://api.groq.com/openai/v1/models';
const MAX_BODY = 400000; // bytes of JSON in one request
const MAX_MESSAGES = 120;
const MAX_TOOLS = 16;
const MAX_ANSWER_TOKENS = 4096;

$settings = [
    'model' => 'openai/gpt-oss-120b', // the Groq model every request uses
    'origins' => ['https://studio.artea.ro'], // pages that may call it
    'per_minute' => 30, // requests one address may make a minute
    'per_day' => 5000, // requests from everyone in a day; 0 for no ceiling
];
$own = __DIR__ . '/settings.php';
if (is_file($own)) {
    try {
        $given = include $own;
        if (is_array($given)) {
            $settings = array_merge($settings, array_intersect_key($given, $settings));
        }
    } catch (\Throwable $e) {
        // A broken settings file leaves the defaults.
    }
}

function cors(string $origin): void
{
    header('Access-Control-Allow-Origin: ' . $origin);
    header('Access-Control-Allow-Methods: POST, GET, OPTIONS');
    header('Access-Control-Allow-Headers: content-type');
    header('Access-Control-Max-Age: 86400');
    header('Vary: Origin');
}

/** Whether an array is a list (0, 1, 2…): PHP 7.4 has no array_is_list. */
function is_list(array $a): bool
{
    return $a === [] || array_keys($a) === range(0, count($a) - 1);
}

/** Sends a JSON answer and ends. */
function answer(int $status, array $body, ?string $origin): void
{
    http_response_code($status);
    header('Content-Type: application/json');
    header('Cache-Control: no-store');
    header('X-Robots-Tag: noindex');
    if ($origin !== null) {
        cors($origin);
    }
    echo json_encode($body, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);
    exit;
}

function problem(int $status, string $message, ?string $origin): void
{
    answer($status, ['error' => ['message' => $message]], $origin);
}

/** The Groq key, or null. The file is read as text, never run, so a slip while pasting cannot
 *  print it. */
function groq_key(): ?string
{
    $env = getenv('GROQ_API_KEY');
    if (is_string($env) && trim($env) !== '') {
        return trim($env);
    }
    $places = [];
    $home = getenv('HOME');
    if (is_string($home) && $home !== '') {
        $places[] = rtrim($home, '/') . '/forma-assistant-key.php';
    }
    $dir = __DIR__;
    for ($i = 0; $i < 12; $i++) {
        $up = dirname($dir);
        if ($up === $dir) {
            break;
        }
        $dir = $up;
        $places[] = $dir . '/forma-assistant-key.php';
    }
    $places[] = __DIR__ . '/key.php';
    foreach ($places as $place) {
        if (!@is_file($place) || !@is_readable($place)) {
            continue;
        }
        $text = @file_get_contents($place, false, null, 0, 4096);
        if (!is_string($text)) {
            continue;
        }
        if (preg_match('/gsk_[A-Za-z0-9_\-]{20,}/', $text, $m)) {
            return $m[0];
        }
        if (preg_match('/return\s*[\'"]([^\'"\s]{20,})[\'"]/', $text, $m) && stripos($m[1], 'PASTE') === false) {
            return $m[1];
        }
    }
    return null;
}

/** Where the counters live: a folder outside the site when there is one to write to. */
function counters(): ?string
{
    $dir = rtrim(sys_get_temp_dir(), '/') . '/forma-assistant-' . substr(sha1(__DIR__), 0, 12);
    if (!is_dir($dir) && !@mkdir($dir, 0700, true) && !is_dir($dir)) {
        return null;
    }
    return is_writable($dir) ? $dir : null;
}

/** Counts one more in `$file` for `$period` and says whether that passes `$limit`. */
function over(string $file, string $period, int $limit): bool
{
    $h = @fopen($file, 'c+');
    if ($h === false) {
        return false;
    }
    $count = 0;
    if (flock($h, LOCK_EX)) {
        $parts = explode(' ', trim((string) stream_get_contents($h)));
        if (count($parts) === 2 && $parts[0] === $period) {
            $count = (int) $parts[1];
        }
        $count++;
        ftruncate($h, 0);
        rewind($h);
        fwrite($h, $period . ' ' . $count);
        fflush($h);
        flock($h, LOCK_UN);
    }
    fclose($h);
    return $count > $limit;
}

/** The brake: a file per address for the minute and one for the day. Without a folder to
 *  count in, nothing is held back. */
function over_limit(array $settings): ?string
{
    $dir = counters();
    if ($dir === null) {
        return null;
    }
    $who = $_SERVER['HTTP_CF_CONNECTING_IP'] ?? $_SERVER['REMOTE_ADDR'] ?? 'unknown';
    $now = time();
    if (random_int(1, 200) === 1) {
        foreach (glob($dir . '/a-*') ?: [] as $old) {
            if ($now - (int) @filemtime($old) > 600) {
                @unlink($old);
            }
        }
    }
    $per_minute = max(1, (int) $settings['per_minute']);
    if (over($dir . '/a-' . sha1((string) $who), (string) intdiv($now, 60), $per_minute)) {
        return 'Too many requests. Try again in a minute.';
    }
    $per_day = (int) $settings['per_day'];
    if ($per_day > 0 && over($dir . '/day', gmdate('Y-m-d', $now), $per_day)) {
        return 'The assistant has reached its limit for today. Try again tomorrow.';
    }
    return null;
}

/** One request to Groq: `[status, body]`, or null when it could not be reached. */
function groq(string $url, string $key, ?string $json): ?array
{
    $test = getenv('FORMA_ASSISTANT_UPSTREAM'); // a stand-in for Groq, for trying this file out
    if (is_string($test) && $test !== '') {
        $url = rtrim($test, '/') . (string) parse_url($url, PHP_URL_PATH);
    }
    $headers = ['Authorization: Bearer ' . $key, 'Accept: application/json'];
    if ($json !== null) {
        $headers[] = 'Content-Type: application/json';
    }
    if (function_exists('curl_init')) {
        $c = curl_init($url);
        $options = [
            CURLOPT_RETURNTRANSFER => true,
            CURLOPT_HTTPHEADER => $headers,
            CURLOPT_CONNECTTIMEOUT => 10,
            CURLOPT_TIMEOUT => 100,
        ];
        if ($json !== null) {
            $options[CURLOPT_POST] = true;
            $options[CURLOPT_POSTFIELDS] = $json;
        }
        curl_setopt_array($c, $options);
        $body = curl_exec($c);
        $status = (int) curl_getinfo($c, CURLINFO_RESPONSE_CODE);
        curl_close($c);
        return is_string($body) && $status > 0 ? [$status, $body] : null;
    }
    $context = stream_context_create(['http' => [
        'method' => $json !== null ? 'POST' : 'GET',
        'header' => implode("\r\n", $headers),
        'content' => (string) $json,
        'timeout' => 100,
        'ignore_errors' => true,
    ]]);
    $body = @file_get_contents($url, false, $context);
    $status = 0;
    foreach ($http_response_header ?? [] as $line) {
        if (preg_match('#^HTTP/\S+\s+(\d{3})#', $line, $m)) {
            $status = (int) $m[1];
        }
    }
    return is_string($body) && $status > 0 ? [$status, $body] : null;
}

/** The account's home folder when this file sits inside it: the folder that holds public_html. */
function account_home(): ?string
{
    $home = getenv('HOME');
    if (is_string($home) && strlen($home) > 1 && strpos(__DIR__ . '/', rtrim($home, '/') . '/') === 0) {
        return rtrim($home, '/');
    }
    $dir = __DIR__;
    for ($i = 0; $i < 12; $i++) {
        $up = dirname($dir);
        if ($up === $dir) {
            break;
        }
        $dir = $up;
        if (@is_dir($dir . '/public_html')) {
            return $dir;
        }
    }
    return null;
}

/** Where a new key is written: the home folder, outside the site, or beside this file when
 *  the home folder cannot be written to. */
function key_place(): string
{
    $home = account_home();
    if ($home !== null && @is_writable($home)) {
        return $home . '/forma-assistant-key.php';
    }
    return __DIR__ . '/key.php';
}
