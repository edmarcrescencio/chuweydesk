<?php

namespace Tests\Feature;

use App\Services\ReleaseRepository;
use Illuminate\Support\Facades\Storage;
use Tests\TestCase;

class LandingDownloadTest extends TestCase
{
    public function test_windows_download_returns_404_when_no_release_is_published(): void
    {
        Storage::fake('local');

        $this->get('/download/windows')->assertNotFound();
    }

    public function test_landing_page_and_windows_download_serve_published_installer(): void
    {
        Storage::fake('local');

        $tmpDir = sys_get_temp_dir().DIRECTORY_SEPARATOR.'chuweydesk-test-'.uniqid();
        mkdir($tmpDir, 0777, true);
        $installerPath = $tmpDir.DIRECTORY_SEPARATOR.'ChuweyDesk_0.8.0_x64-setup.exe';
        file_put_contents($installerPath, 'MZ-fake-windows-installer-bytes');

        try {
            app(ReleaseRepository::class)->publish(
                version: '0.8.0',
                notes: 'Initial release',
                platform: 'windows-x86_64',
                installerPath: $installerPath,
                signature: 'fake-minisign-signature',
            );

            $landing = $this->get('/');
            $landing->assertOk();
            $props = $landing->viewData('landingProps');
            $this->assertSame('0.8.0', $props['release']['version']);
            $this->assertSame('ChuweyDesk_0.8.0_x64-setup.exe', $props['release']['file']);
            $this->assertStringEndsWith('/download/windows', $props['release']['download_url']);

            $response = $this->get('/download/windows');
            $response->assertOk();
            $response->assertHeader('Content-Type', 'application/octet-stream');
            $response->assertDownload('ChuweyDesk_0.8.0_x64-setup.exe');
            $this->assertSame('MZ-fake-windows-installer-bytes', $response->streamedContent());
        } finally {
            @unlink($installerPath);
            @rmdir($tmpDir);
        }
    }

    public function test_fresh_deploy_falls_back_to_bundled_windows_installer(): void
    {
        Storage::fake('local');
        config()->set('chuweydesk.bundled_releases_path', base_path('releases'));

        $manifest = json_decode((string) file_get_contents(base_path('releases/manifest.json')), true, 512, JSON_THROW_ON_ERROR);
        $expectedVersion = $manifest['version'];
        $expectedFile = $manifest['platforms']['windows-x86_64']['file'];

        $landing = $this->get('/');
        $landing->assertOk();
        $props = $landing->viewData('landingProps');
        $this->assertSame($expectedVersion, $props['release']['version']);
        $this->assertSame($expectedFile, $props['release']['file']);
        $this->assertGreaterThan(1_000_000, $props['release']['size_bytes']);

        $response = $this->get('/download/windows');
        $response->assertOk();
        $response->assertHeader('Content-Type', 'application/octet-stream');
        $response->assertDownload($expectedFile);
    }
}
