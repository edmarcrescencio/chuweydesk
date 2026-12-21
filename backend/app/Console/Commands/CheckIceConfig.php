<?php

namespace App\Console\Commands;

use Illuminate\Console\Attributes\Description;
use Illuminate\Console\Attributes\Signature;
use Illuminate\Console\Command;

#[Signature('ice:check {--skip-connect : Validate URLs and DNS without opening TCP sockets to coturn}')]
#[Description('Verify STUN/TURN URLs, detect CDN/Cloudflare proxy mismatches, and test coturn reachability')]
class CheckIceConfig extends Command
{
    public function handle(): int
    {
        $stun = $this->parseCsv((string) config('chuweydesk.turn.stun_urls'));
        $turn = $this->parseCsv((string) config('chuweydesk.turn.turn_urls'));
        $secret = (string) config('chuweydesk.turn.secret');
        $publicIp = trim((string) env('PUBLIC_IP', ''));

        $ok = true;

        if ($stun === []) {
            $this->error('CHUWEYDESK_STUN_URLS is empty. Cross-network P2P connections will fail.');
            $ok = false;
        }
        if ($turn === []) {
            $this->error('CHUWEYDESK_TURN_URLS is empty. Strict NAT / firewall fallback will fail.');
            $ok = false;
        }
        if ($secret === '') {
            $this->error('CHUWEYDESK_TURN_SECRET is empty. TURN credentials will not be issued.');
            $ok = false;
        }

        $targets = [];
        foreach (array_merge($stun, $turn) as $url) {
            $parsed = $this->parseIceUrl($url);
            if ($parsed === null) {
                $this->error("Invalid STUN/TURN URL: {$url}");
                $ok = false;

                continue;
            }

            [$scheme, $host, $port] = $parsed;
            $resolved = filter_var($host, FILTER_VALIDATE_IP) ? $host : gethostbyname($host);

            if ($resolved === $host && ! filter_var($host, FILTER_VALIDATE_IP)) {
                $this->error("DNS lookup failed for {$url} (host: {$host})");
                $ok = false;

                continue;
            }

            if ($publicIp !== '' && $resolved !== $publicIp) {
                $this->error(
                    "{$url} resolves to {$resolved}, which does NOT match PUBLIC_IP ({$publicIp}). "
                    .'If your domain is behind Cloudflare or a CDN proxy, port 3478 will be dropped. '
                    ."Set CHUWEYDESK_STUN_URLS=stun:{$publicIp}:3478 and CHUWEYDESK_TURN_URLS=turn:{$publicIp}:3478?transport=udp,turn:{$publicIp}:3478?transport=tcp."
                );
                $ok = false;
            } else {
                $this->info("OK  {$url} -> {$resolved}:{$port}");
            }

            if ($scheme === 'turn' || $scheme === 'turns') {
                $targets["{$resolved}:{$port}"] = [$resolved, $port];
            }
        }

        if (! $this->option('skip-connect')) {
            foreach ($targets as $label => [$ip, $port]) {
                $errno = 0;
                $errstr = '';
                $sock = @fsockopen($ip, $port, $errno, $errstr, 3.0);
                if ($sock === false) {
                    $this->error("FAIL TCP connect to TURN {$label} failed: {$errstr} ({$errno}). Check coturn and firewall port {$port}.");
                    $ok = false;
                } else {
                    fclose($sock);
                    $this->info("OK  TCP connect to TURN {$label} succeeded.");
                }
            }
        }

        return $ok ? self::SUCCESS : self::FAILURE;
    }

    /**
     * @return array<int, string>
     */
    private function parseCsv(string $csv): array
    {
        return array_values(array_filter(array_map('trim', explode(',', $csv))));
    }

    /**
     * Parses `stun:host:port` or `turn:host:port?transport=tcp`.
     *
     * @return array{0: string, 1: string, 2: int}|null
     */
    private function parseIceUrl(string $url): ?array
    {
        if (! preg_match('/^(stuns?|turns?):([^:?]+)(?::(\d+))?(?:\?.*)?$/i', $url, $m)) {
            return null;
        }

        $scheme = strtolower($m[1]);
        $host = $m[2];
        $port = isset($m[3]) && $m[3] !== '' ? (int) $m[3] : ($scheme === 'turns' || $scheme === 'stuns' ? 5349 : 3478);

        return [$scheme, $host, $port];
    }
}
