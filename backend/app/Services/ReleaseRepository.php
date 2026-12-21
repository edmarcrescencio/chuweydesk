<?php

namespace App\Services;

use Illuminate\Contracts\Filesystem\Filesystem;
use Illuminate\Http\File;
use Illuminate\Support\Facades\Storage;

/**
 * Published desktop releases for the in-app updater and public download endpoint.
 *
 * Releases live on the `local` disk under `updates/`: the installer files and a
 * `manifest.json` describing the latest version per platform. When no newer release
 * has been published to storage (e.g., on a fresh container deploy), the repository
 * falls back to the bundled release shipped in `backend/releases/`.
 */
class ReleaseRepository
{
    public const DIRECTORY = 'updates';

    private function disk(): Filesystem
    {
        return Storage::disk('local');
    }

    private function bundledDir(): ?string
    {
        $dir = config('chuweydesk.bundled_releases_path');

        return is_string($dir) && $dir !== '' && is_dir($dir) ? $dir : null;
    }

    /**
     * @return array{version: string, notes: string, pub_date: string, platforms: array<string, array{file: string, signature: string}>}|null
     */
    private function storageManifest(): ?array
    {
        $path = self::DIRECTORY.'/manifest.json';
        if (! $this->disk()->exists($path)) {
            return null;
        }
        $data = json_decode((string) $this->disk()->get($path), true);

        return is_array($data) && isset($data['version']) ? $data : null;
    }

    /**
     * @return array{version: string, notes: string, pub_date: string, platforms: array<string, array{file: string, signature: string}>}|null
     */
    private function bundledManifest(): ?array
    {
        $dir = $this->bundledDir();
        if ($dir === null) {
            return null;
        }
        $manifestPath = $dir.DIRECTORY_SEPARATOR.'manifest.json';
        if (! is_file($manifestPath)) {
            return null;
        }
        $data = json_decode((string) file_get_contents($manifestPath), true);

        return is_array($data) && isset($data['version']) ? $data : null;
    }

    /**
     * Returns the active manifest and its source ('storage' or 'bundled'), picking
     * whichever has the higher semantic version (preferring storage on equal versions).
     *
     * @return array{source: 'storage'|'bundled', manifest: array{version: string, notes: string, pub_date: string, platforms: array<string, array{file: string, signature: string}>}}|null
     */
    private function active(): ?array
    {
        $storage = $this->storageManifest();
        $bundled = $this->bundledManifest();

        if ($storage === null && $bundled === null) {
            return null;
        }
        if ($storage !== null && $bundled === null) {
            return ['source' => 'storage', 'manifest' => $storage];
        }
        if ($storage === null && $bundled !== null) {
            return ['source' => 'bundled', 'manifest' => $bundled];
        }

        if (version_compare($bundled['version'], $storage['version'], '>')) {
            return ['source' => 'bundled', 'manifest' => $bundled];
        }

        return ['source' => 'storage', 'manifest' => $storage];
    }

    /**
     * @return array{version: string, notes: string, pub_date: string, platforms: array<string, array{file: string, signature: string}>}|null
     */
    public function manifest(): ?array
    {
        return $this->active()['manifest'] ?? null;
    }

    /**
     * The update for a platform when it is newer than `$currentVersion`.
     *
     * @return array{version: string, notes: string, pub_date: string, file: string, signature: string}|null
     */
    public function updateFor(string $platform, string $currentVersion): ?array
    {
        $manifest = $this->manifest();
        $entry = $manifest['platforms'][$platform] ?? null;
        if ($manifest === null || $entry === null || ! version_compare($manifest['version'], $currentVersion, '>')) {
            return null;
        }

        return [
            'version' => $manifest['version'],
            'notes' => $manifest['notes'],
            'pub_date' => $manifest['pub_date'],
            'file' => $entry['file'],
            'signature' => $entry['signature'],
        ];
    }

    /**
     * Absolute path of a published file, or null if it isn't one.
     */
    public function pathFor(string $file): ?string
    {
        $active = $this->active();
        if ($active === null || basename($file) !== $file) {
            return null;
        }

        $published = collect($active['manifest']['platforms'] ?? [])->pluck('file');
        if (! $published->contains($file)) {
            return null;
        }

        if ($active['source'] === 'storage') {
            $path = self::DIRECTORY.'/'.$file;

            return $this->disk()->exists($path) ? $this->disk()->path($path) : null;
        }

        $dir = $this->bundledDir();
        if ($dir === null) {
            return null;
        }
        $bundledPath = $dir.DIRECTORY_SEPARATOR.$file;

        return is_file($bundledPath) ? $bundledPath : null;
    }

    public function publish(string $version, string $notes, string $platform, string $installerPath, string $signature): void
    {
        $file = basename($installerPath);
        $this->disk()->putFileAs(self::DIRECTORY, new File($installerPath), $file);

        $manifest = $this->storageManifest();
        if ($manifest === null || $manifest['version'] !== $version) {
            $manifest = ['version' => $version, 'platforms' => []];
        }
        $manifest['notes'] = $notes;
        $manifest['pub_date'] = now()->toIso8601String();
        $manifest['platforms'][$platform] = ['file' => $file, 'signature' => trim($signature)];
        $this->disk()->put(self::DIRECTORY.'/manifest.json', json_encode($manifest, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES));
    }
}
