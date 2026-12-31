<?php
// Forma's assistant proxy for ordinary PHP hosting (cPanel): it stands between studio.artea.ro
// and Groq, so the Groq key never reaches a browser. It forwards one kind of request (a chat
// completion with tools), from Forma's own pages only, with the model and the sizes fixed in
// lib.php. The same job as ../worker.js, for a host that runs PHP.
//
// Forma posts to <this folder>/index.php/chat (or <this folder>/chat with the .htaccess here).
// The key is read from a file that is never served:
//   forma-assistant-key.php   in the account's home folder or any folder above this one
//                             (above public_html is the place for it), or, failing that,
//   key.php                   beside this file, which .htaccess refuses to serve.
// setup.php writes that file from a form, once. Optional settings.php beside this file returns
// an array that replaces any of $settings in lib.php.
//
// What it cannot do: stop someone determined from copying a request out of the browser and
// repeating it from a script. The limits slow that down; a spending limit on the Groq account
// is what bounds it.

declare(strict_types=1);

require __DIR__ . '/lib.php';

@set_time_limit(120);

$method = $_SERVER['REQUEST_METHOD'] ?? 'GET';
$origin = $_SERVER['HTTP_ORIGIN'] ?? '';
$known = in_array($origin, (array) $settings['origins'], true);
$path = rtrim((string) parse_url($_SERVER['REQUEST_URI'] ?? '/', PHP_URL_PATH), '/');
$chat = substr($path, -5) === '/chat' || rtrim((string) ($_SERVER['PATH_INFO'] ?? ''), '/') === '/chat';

if ($method === 'OPTIONS') {
    if ($known) {
        http_response_code(204);
        cors($origin);
    } else {
        http_response_code(403);
    }
    exit;
}

// A plain look at the address says whether it is set up, and nothing else. `?test` also asks
// Groq whether it takes the key, which costs nothing.
if ($method === 'GET') {
    $key = groq_key();
    $said = ['ok' => true, 'service' => 'forma-assistant', 'model' => (string) $settings['model'], 'key' => $key !== null];
    if ($key !== null && isset($_GET['test'])) {
        $late = over_limit($settings);
        if ($late !== null) {
            problem(429, $late, $known ? $origin : null);
        }
        $reply = groq(GROQ_MODELS, $key, null);
        $said['groq'] = $reply === null ? 'unreachable' : ($reply[0] === 200 ? 'ok' : 'refused (' . $reply[0] . ')');
        if ($reply !== null && $reply[0] === 200) {
            $models = json_decode($reply[1], true);
            $ids = is_array($models) ? array_column((array) ($models['data'] ?? []), 'id') : [];
            $said['model_known'] = in_array($settings['model'], $ids, true);
        }
    }
    answer(200, $said, $known ? $origin : null);
}

if ($method !== 'POST' || !$chat) {
    problem(404, 'Not found', $known ? $origin : null);
}
if (!$known) {
    problem(403, 'This address answers Forma only.', null);
}
$key = groq_key();
if ($key === null) {
    problem(503, 'The assistant is not set up yet: its key is missing.', $origin);
}
$late = over_limit($settings);
if ($late !== null) {
    problem(429, $late, $origin);
}

$text = (string) file_get_contents('php://input', false, null, 0, MAX_BODY + 1);
if (strlen($text) > MAX_BODY) {
    problem(413, 'The conversation is too long. Start a new chat.', $origin);
}
$asked = json_decode($text, true);
if (!is_array($asked)) {
    problem(400, 'Not JSON.', $origin);
}
$messages = $asked['messages'] ?? null;
if (!is_array($messages) || !is_list($messages) || count($messages) === 0 || count($messages) > MAX_MESSAGES) {
    problem(400, '`messages` must be a list of 1 to ' . MAX_MESSAGES . '.', $origin);
}
$tools = isset($asked['tools']) && is_array($asked['tools']) && is_list($asked['tools'])
    ? array_slice($asked['tools'], 0, MAX_TOOLS)
    : [];

// Only these fields go on: the model, the sizes and the key are this file's to choose. The
// messages and tools are cut out of the request as they were sent, not written out again, so
// an empty `{}` stays an object.
$sent = json_decode($text);
$body = [
    'model' => (string) $settings['model'],
    'messages' => $sent->messages,
    'temperature' => 0.2,
    'max_completion_tokens' => MAX_ANSWER_TOKENS,
    'stream' => false,
];
if (count($tools) > 0) {
    $body['tools'] = array_slice($sent->tools, 0, MAX_TOOLS);
    $body['tool_choice'] = 'auto';
}

$reply = groq(GROQ, $key, json_encode($body, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE));
if ($reply === null) {
    problem(502, 'Groq could not be reached.', $origin);
}
// Groq's answer as it is, errors too: Forma says them to the person.
http_response_code($reply[0]);
header('Content-Type: application/json');
header('Cache-Control: no-store');
cors($origin);
echo $reply[1];
