<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

/**
 * Unattended access. The server stores only whether a device accepts unattended
 * requests; the password itself never leaves the host computer.
 */
return new class extends Migration
{
    public function up(): void
    {
        Schema::table('devices', function (Blueprint $table): void {
            $table->boolean('unattended_enabled')->default(false)->after('application_version');
        });

        Schema::table('connection_sessions', function (Blueprint $table): void {
            $table->string('access_mode', 16)->default('attended')->after('status');
            // Lockout queries: recent failed unattended attempts per target / requester.
            $table->index(['target_device_id', 'access_mode', 'disconnect_reason', 'ended_at'], 'cs_unattended_target_failures');
            $table->index(['requester_device_id', 'access_mode', 'disconnect_reason', 'ended_at'], 'cs_unattended_requester_failures');
        });
    }

    public function down(): void
    {
        Schema::table('connection_sessions', function (Blueprint $table): void {
            $table->dropIndex('cs_unattended_target_failures');
            $table->dropIndex('cs_unattended_requester_failures');
            $table->dropColumn('access_mode');
        });

        Schema::table('devices', function (Blueprint $table): void {
            $table->dropColumn('unattended_enabled');
        });
    }
};
