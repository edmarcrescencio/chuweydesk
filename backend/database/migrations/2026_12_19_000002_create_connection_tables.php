<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('connection_sessions', function (Blueprint $table) {
            $table->id();
            $table->uuid('session_uuid')->unique();
            // Nullable + nullOnDelete: history survives when a device is deleted.
            $table->foreignId('requester_device_id')->nullable()->constrained('devices')->nullOnDelete();
            $table->foreignId('target_device_id')->nullable()->constrained('devices')->nullOnDelete();
            $table->string('status', 24);
            // When an unanswered request expires.
            $table->timestamp('expires_at')->nullable();
            $table->timestamp('approved_at')->nullable();
            $table->timestamp('started_at')->nullable();
            $table->timestamp('ended_at')->nullable();
            $table->unsignedInteger('duration_seconds')->nullable();
            $table->string('disconnect_reason', 64)->nullable();
            $table->timestamps();

            $table->index(['requester_device_id', 'status']);
            $table->index(['target_device_id', 'status']);
            $table->index(['status', 'expires_at']);
            $table->index('created_at');
        });

        Schema::create('connection_permissions', function (Blueprint $table) {
            $table->id();
            $table->foreignId('session_id')->unique()->constrained('connection_sessions')->cascadeOnDelete();
            $table->boolean('allow_view_screen')->default(true);
            $table->boolean('allow_mouse_control')->default(false);
            $table->boolean('allow_keyboard_control')->default(false);
            $table->timestamps();
        });

        // Audit trail. session_id is nullable so device-level security events (registration,
        // token rotation, deletion) are recorded too. Never stores screen content or keystrokes.
        Schema::create('connection_logs', function (Blueprint $table) {
            $table->id();
            $table->foreignId('session_id')->nullable()->constrained('connection_sessions')->cascadeOnDelete();
            $table->foreignId('device_id')->nullable()->constrained('devices')->nullOnDelete();
            $table->string('event_type', 48)->index();
            $table->json('event_details')->nullable();
            $table->string('ip_address', 45)->nullable();
            $table->timestamp('created_at')->useCurrent()->index();
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('connection_logs');
        Schema::dropIfExists('connection_permissions');
        Schema::dropIfExists('connection_sessions');
    }
};
