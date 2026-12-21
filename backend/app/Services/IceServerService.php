<?php

namespace App\Services;

use App\Models\ConnectionSession;
use Illuminate\Support\Carbon;

/**
 * STUN/TURN servers for one session.
 *
 * TURN uses coturn's REST API scheme (`use-auth-secret`): the username is
 * "<expiry unix time>:<session uuid>" and the password is
 * base64(HMAC-SHA1(static-auth-secret, username)). Credentials are short-lived and
 * scoped to a session; the shared secret never leaves the server.
 */
class IceServerService
{
    /**
     * @return array{ice_servers: array<int, array<string, mixed>>, expires_at: string}
     */
    public function forSession(ConnectionSession $session): array
    {
        $expires = Carbon::now()->addSeconds(config('chuweydesk.turn.ttl'));
        $servers = [];

        $stun = $this->urls(config('chuweydesk.turn.stun_urls'));
        if ($stun !== []) {
            $servers[] = ['urls' => $stun];
        }

        $turn = $this->urls(config('chuweydesk.turn.turn_urls'));
        $secret = config('chuweydesk.turn.secret');
        if ($turn !== [] && is_string($secret) && $secret !== '') {
            $username = $expires->getTimestamp().':'.$session->session_uuid;
            $servers[] = [
                'urls' => $turn,
                'username' => $username,
                'credential' => base64_encode(hash_hmac('sha1', $username, $secret, true)),
            ];
        }

        return ['ice_servers' => $servers, 'expires_at' => $expires->toIso8601String()];
    }

    /**
     * @return array<int, string>
     */
    private function urls(?string $csv): array
    {
        return array_values(array_filter(array_map('trim', explode(',', (string) $csv))));
    }
}
