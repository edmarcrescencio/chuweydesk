<?php

namespace App\Console\Commands;

use App\Services\ConnectionService;
use Illuminate\Console\Attributes\Description;
use Illuminate\Console\Attributes\Signature;
use Illuminate\Console\Command;

#[Signature('connections:sweep')]
#[Description('End approved/connected sessions that never connected, lost a participant, or hit the time limit')]
class SweepStaleSessions extends Command
{
    public function handle(ConnectionService $connections): int
    {
        $counts = $connections->sweepStale();
        $this->info(sprintf(
            'Ended %d session(s): %d media timeout, %d participant gone, %d time limit.',
            array_sum($counts),
            $counts['media_timeout'],
            $counts['participant_gone'],
            $counts['time_limit'],
        ));

        return self::SUCCESS;
    }
}
