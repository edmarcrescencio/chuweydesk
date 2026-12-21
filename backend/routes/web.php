<?php

use App\Services\ReleaseRepository;
use Illuminate\Support\Facades\Route;

Route::get('/', function (ReleaseRepository $releases) {
    $manifest = $releases->manifest();
    $windows = $manifest['platforms']['windows-x86_64'] ?? null;

    $release = $manifest !== null && $windows !== null ? [
        'version' => $manifest['version'],
        'notes' => $manifest['notes'] ?? null,
        'pub_date' => $manifest['pub_date'] ?? null,
        'file' => $windows['file'],
        'download_url' => route('api.v1.updates.download', ['file' => $windows['file']]),
    ] : null;

    $serverHost = parse_url((string) config('app.url'), PHP_URL_HOST) ?: request()->getHost();

    return view('welcome', [
        'landingProps' => [
            'appName' => config('app.name', 'ChuweyDesk'),
            'serverHost' => $serverHost,
            'release' => $release,
        ],
    ]);
});
