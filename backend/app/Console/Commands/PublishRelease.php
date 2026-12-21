<?php

namespace App\Console\Commands;

use App\Services\ReleaseRepository;
use Illuminate\Console\Attributes\Description;
use Illuminate\Console\Attributes\Signature;
use Illuminate\Console\Command;

#[Signature('releases:publish {version : Semantic version, e.g. 0.7.0} {installer : Path to the signed installer} {--platform=windows-x86_64} {--notes=}')]
#[Description('Publish a signed desktop release for the in-app updater (needs <installer>.sig next to the installer)')]
class PublishRelease extends Command
{
    public function handle(ReleaseRepository $releases): int
    {
        $version = (string) $this->argument('version');
        $installer = (string) $this->argument('installer');
        $signaturePath = $installer.'.sig';

        if (! preg_match('/^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$/', $version)) {
            $this->error('Version must look like 1.2.3.');

            return self::FAILURE;
        }
        if (! is_file($installer) || ! is_file($signaturePath)) {
            $this->error('Installer or its .sig file not found. Build with createUpdaterArtifacts and the signing key set.');

            return self::FAILURE;
        }

        $releases->publish($version, (string) $this->option('notes'), (string) $this->option('platform'), $installer, (string) file_get_contents($signaturePath));
        $this->info("Published {$version} for {$this->option('platform')}.");

        return self::SUCCESS;
    }
}
