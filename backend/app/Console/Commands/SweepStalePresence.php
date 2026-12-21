<?php

namespace App\Console\Commands;

use App\Services\PresenceService;
use Illuminate\Console\Attributes\Description;
use Illuminate\Console\Attributes\Signature;
use Illuminate\Console\Command;

#[Signature('presence:sweep')]
#[Description('Mark devices offline whose last heartbeat is older than the presence TTL')]
class SweepStalePresence extends Command
{
    public function handle(PresenceService $presence): int
    {
        $count = $presence->sweepStale();
        $this->info("Marked {$count} device(s) offline.");

        return self::SUCCESS;
    }
}
