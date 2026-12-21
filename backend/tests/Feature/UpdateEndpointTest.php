<?php

namespace Tests\Feature;

use App\Services\ReleaseRepository;
use Illuminate\Support\Facades\Storage;
use Tests\TestCase;

class UpdateEndpointTest extends TestCase
{
    private string $installer;

    protected function setUp(): void
    {
        parent::setUp();
        Storage::fake('local');
        $this->installer = sys_get_temp_dir().'/ChuweyDesk_0.8.0_x64-setup.exe';
        file_put_contents($this->installer, 'installer-bytes');
        file_put_contents($this->installer.'.sig', "signature-base64\n");
    }

    protected function tearDown(): void
    {
        @unlink($this->installer);
        @unlink($this->installer.'.sig');
        parent::tearDown();
    }

    private function publish(): void
    {
        $this->artisan('releases:publish', ['version' => '0.8.0', 'installer' => $this->installer, '--notes' => 'Faster encoding'])
            ->expectsOutput('Published 0.8.0 for windows-x86_64.')
            ->assertSuccessful();
    }

    public function test_no_release_means_no_update(): void
    {
        $this->get('/api/v1/updates/windows/x86_64/0.7.0')->assertNoContent();
    }

    public function test_newer_release_is_offered_with_its_signature(): void
    {
        $this->publish();

        $this->getJson('/api/v1/updates/windows/x86_64/0.7.0')
            ->assertOk()
            ->assertJsonPath('version', '0.8.0')
            ->assertJsonPath('notes', 'Faster encoding')
            ->assertJsonPath('signature', 'signature-base64')
            ->assertJsonPath('url', route('api.v1.updates.download', ['file' => 'ChuweyDesk_0.8.0_x64-setup.exe']));
    }

    public function test_same_or_newer_client_gets_no_update(): void
    {
        $this->publish();

        $this->get('/api/v1/updates/windows/x86_64/0.8.0')->assertNoContent();
        $this->get('/api/v1/updates/windows/x86_64/0.9.1')->assertNoContent();
    }

    public function test_other_platforms_get_no_update(): void
    {
        $this->publish();

        $this->get('/api/v1/updates/darwin/aarch64/0.1.0')->assertNoContent();
    }

    public function test_only_published_files_can_be_downloaded(): void
    {
        $this->publish();
        Storage::disk('local')->put(ReleaseRepository::DIRECTORY.'/manifest-secret.txt', 'x');

        $this->get('/api/v1/updates/download/ChuweyDesk_0.8.0_x64-setup.exe')->assertOk()->assertDownload('ChuweyDesk_0.8.0_x64-setup.exe');
        $this->get('/api/v1/updates/download/manifest.json')->assertNotFound();
        $this->get('/api/v1/updates/download/manifest-secret.txt')->assertNotFound();
        $this->get('/api/v1/updates/download/..%2F.env')->assertNotFound();
    }

    public function test_publish_requires_a_signature_and_valid_version(): void
    {
        unlink($this->installer.'.sig');
        $this->artisan('releases:publish', ['version' => '0.8.0', 'installer' => $this->installer])->assertFailed();
        $this->artisan('releases:publish', ['version' => 'latest', 'installer' => $this->installer])->assertFailed();
    }
}
