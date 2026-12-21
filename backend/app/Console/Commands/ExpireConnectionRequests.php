<?php

namespace App\Console\Commands;

use App\Services\ConnectionService;
use Illuminate\Console\Attributes\Description;
use Illuminate\Console\Attributes\Signature;
use Illuminate\Console\Command;

#[Signature('connections:expire')]
#[Description('Expire connection requests that were not answered in time and notify both devices')]
class ExpireConnectionRequests extends Command
{
    public function handle(ConnectionService $connections): int
    {
        $count = $connections->expireDue();
        $this->info("Expired {$count} request(s).");

        return self::SUCCESS;
    }
}
