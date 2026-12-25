// Every #[tauri::command] registered in `invoke_handler!` (src/lib.rs) must be listed here too
// — Tauri v2 only auto-generates the `allow-<command>`/`deny-<command>` permissions that
// `capabilities/default.json` references for commands named in this list.
//
// A command missing from this list still compiles and still registers: it fails only at
// runtime, as `Command <name> not allowed by ACL`, and only on the code path that calls it.
// `caf-core/tests/arch.rs::tauri_command_registry_build_script_and_acl_agree` keeps this
// list, the invoke handler, and capabilities/default.json in lockstep so that can't recur.
const COMMANDS: &[&str] = &[
    // Window controls
    "window_minimize",
    "window_maximize",
    "window_close",
    "window_start_dragging",
    // Vault & Security
    "is_vault_initialized",
    "validate_vault_password",
    "lock_vault",
    "change_master_password",
    "reset_vault",
    // Multi-Profile
    "list_profiles",
    "save_profile",
    "verify_pin",
    // Sample Vertical Slice (Notes)
    "list_notes",
    "save_note",
    "delete_note",
    // Generic AI
    "get_ai_settings",
    "save_ai_settings",
    "set_ai_api_key",
    "clear_ai_api_key",
    "ai_preview_context",
    "ai_chat",
    // Unified Master AI Engine
    "ai_get_providers",
    "ai_save_provider",
    "ai_delete_provider",
    "ai_get_routing_matrix",
    "ai_save_routing_rule",
    "ai_get_personas",
    "ai_save_persona",
    "ai_delete_persona",
    "ai_get_habits",
    "ai_search_habits",
    "ai_toggle_habit_pin",
    "ai_delete_habit",
    "ai_get_skills",
    "ai_save_skill",
    "ai_delete_skill",
    "ai_dispatch_task",
    "ai_dispatch_task_with_skill",
    // Feedback & Crash Reporting
    "submit_feedback",
    "get_pending_crash_report",
    "dismiss_crash_report",
    // Backup & Restore
    "export_encrypted_backup",
    "import_encrypted_backup",
    // Preferences
    "get_performance_prefs",
    "set_performance_prefs",
    // Env Hub
    "env_hub_state",
    "env_hub_rescan",
    "env_hub_project_context",
    // bit.my.id and public invoice links
    "bitmyid_status",
    "bitmyid_login",
    "bitmyid_logout",
    "bitmyid_shorten",
    // GCC server
    "gcc_login",
    "gcc_login_2fa",
    "gcc_session",
    "gcc_logout",
    "gcc_list",
    "gcc_invoice_get",
    "gcc_invoice_save",
    "gcc_invoice_status",
    "gcc_invoice_delete",
    "gcc_invoice_pdf",
    "gcc_invoice_public_link",
    "gcc_transaction_save",
    "gcc_transaction_delete",
    "gcc_client_save",
    "gcc_client_deactivate",
    "gcc_license_issue",
    "gcc_license_revoke",
    "gcc_license_resend",
    "gcc_project_save",
    "gcc_project_archive",
    "gcc_content_save",
    "gcc_content_publish",
    "gcc_content_delete",
    // Vault session & billing
    "is_vault_unlocked",
    "auto_unlock_vault",
    "billing_request_otp",
    "billing_verify_otp",
    "billing_activate_license",
    "billing_get_effective_state",
    "billing_create_checkout",
    "billing_poll_checkout",
    "billing_sign_out",
];

fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("gagal menjalankan tauri-build");
}
