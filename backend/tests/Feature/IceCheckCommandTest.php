<?php

namespace Tests\Feature;

use Tests\TestCase;

class IceCheckCommandTest extends TestCase
{
    public function test_ice_check_succeeds_with_valid_direct_ip_urls(): void
    {
        config()->set('chuweydesk.turn.stun_urls', 'stun:203.0.113.10:3478');
        config()->set('chuweydesk.turn.turn_urls', 'turn:203.0.113.10:3478?transport=udp,turn:203.0.113.10:3478?transport=tcp');
        config()->set('chuweydesk.turn.secret', 'test-turn-secret');

        $this->artisan('ice:check', ['--skip-connect' => true])
            ->expectsOutputToContain('OK  stun:203.0.113.10:3478 -> 203.0.113.10:3478')
            ->assertSuccessful();
    }

    public function test_ice_check_fails_when_stun_or_turn_missing(): void
    {
        config()->set('chuweydesk.turn.stun_urls', '');
        config()->set('chuweydesk.turn.turn_urls', '');
        config()->set('chuweydesk.turn.secret', '');

        $this->artisan('ice:check', ['--skip-connect' => true])
            ->expectsOutputToContain('CHUWEYDESK_STUN_URLS is empty')
            ->expectsOutputToContain('CHUWEYDESK_TURN_URLS is empty')
            ->expectsOutputToContain('CHUWEYDESK_TURN_SECRET is empty')
            ->assertFailed();
    }

    public function test_ice_check_flags_mismatched_public_ip(): void
    {
        $prev = getenv('PUBLIC_IP');
        putenv('PUBLIC_IP=203.0.113.10');
        $_ENV['PUBLIC_IP'] = '203.0.113.10';
        $_SERVER['PUBLIC_IP'] = '203.0.113.10';

        try {
            config()->set('chuweydesk.turn.stun_urls', 'stun:104.21.22.73:3478');
            config()->set('chuweydesk.turn.turn_urls', 'turn:104.21.22.73:3478?transport=udp');
            config()->set('chuweydesk.turn.secret', 'test-turn-secret');

            $this->artisan('ice:check', ['--skip-connect' => true])
                ->expectsOutputToContain('does NOT match PUBLIC_IP (203.0.113.10)')
                ->assertFailed();
        } finally {
            if ($prev === false) {
                putenv('PUBLIC_IP');
                unset($_ENV['PUBLIC_IP'], $_SERVER['PUBLIC_IP']);
            } else {
                putenv("PUBLIC_IP={$prev}");
                $_ENV['PUBLIC_IP'] = $prev;
                $_SERVER['PUBLIC_IP'] = $prev;
            }
        }
    }
}
