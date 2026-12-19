//! Thai and English UI strings. The macro guarantees both languages define every key.

use crate::config_store::LoadNotice;
use crate::core::{AppError, ApplyBlocked};
use crate::discord::{IpcError, IpcOp};
use crate::model::{ActivityType, Language};
use crate::validation::{Field, FieldIssue, Issue};

macro_rules! strings {
    ($($key:ident => $th:expr, $en:expr;)*) => {
        pub struct Strings { $(pub $key: &'static str,)* }
        pub const TH: Strings = Strings { $($key: $th,)* };
        pub const EN: Strings = Strings { $($key: $en,)* };
    };
}

strings! {
    app_title => "Discord Activity Studio", "Discord Activity Studio";
    profiles => "โปรไฟล์", "PROFILES";
    new_profile => "+ สร้าง", "+ New";
    new_profile_name => "โปรไฟล์ใหม่", "New profile";
    copy_suffix => "(สำเนา)", "(copy)";
    empty_profiles_title => "ยังไม่มีโปรไฟล์", "No profiles yet";
    empty_profiles_body => "สร้างโปรไฟล์เพื่อกำหนดสถานะที่จะแสดงบน Discord", "Create a profile to define what Discord shows.";
    create_profile => "สร้างโปรไฟล์", "Create profile";
    no_selection => "เลือกโปรไฟล์จากรายการด้านซ้าย", "Select a profile on the left.";
    disabled_tag => "ปิดใช้", "OFF";
    live_tag => "LIVE", "LIVE";

    profile_name => "ชื่อโปรไฟล์", "Profile name";
    enabled => "เปิดใช้งานโปรไฟล์นี้", "Profile enabled";
    duplicate => "ทำสำเนา", "Duplicate";
    delete => "ลบ", "Delete";
    move_up => "เลื่อนขึ้น", "Move up";
    move_down => "เลื่อนลง", "Move down";

    tab_general => "ทั่วไป", "General";
    tab_images => "รูปภาพ", "Images";
    tab_more => "เวลาและปุ่ม", "Time & buttons";
    search_profiles => "ค้นหาโปรไฟล์", "Search profiles";
    no_search_results => "ไม่พบโปรไฟล์ที่ตรงกับคำค้น", "No profile matches your search";
    toast_applied => "กำลังแสดง: {name}", "Now showing: {name}";
    toast_cleared => "เอา Activity ออกแล้ว", "Activity cleared";
    toast_auto => "สลับอัตโนมัติ → {name}", "Auto-switched → {name}";
    toast_auto_back => "แอปปิดแล้ว กลับไปโปรไฟล์ก่อนหน้า", "App closed, back to the previous profile";
    toast_saved_failed => "บันทึกไม่สำเร็จ", "Could not save";
    section_activity => "กิจกรรม", "ACTIVITY";
    section_images => "รูปภาพ", "IMAGES";
    section_time => "เวลา", "TIME";
    section_buttons => "ปุ่ม", "BUTTONS";
    activity_type => "ประเภท", "Type";
    activity_name => "ชื่อกิจกรรม", "Activity name";
    activity_name_hint => "Discord มักแสดงชื่อแอปพลิเคชันแทนช่องนี้", "Discord usually shows the application name instead";
    details => "รายละเอียด (Details)", "Details";
    state => "สถานะ (State)", "State";
    large_image_key => "รูปใหญ่: image key หรือ https URL", "Large image key or https URL";
    large_image_text => "ข้อความเมื่อชี้รูปใหญ่", "Large image tooltip";
    small_image_key => "รูปเล็ก: image key หรือ https URL", "Small image key or https URL";
    small_image_text => "ข้อความเมื่อชี้รูปเล็ก", "Small image tooltip";
    images_hint => "Image key คือชื่อ asset ที่อัปโหลดไว้ใน Discord Developer Portal", "An image key is the name of an asset uploaded in the Discord Developer Portal.";
    show_elapsed => "แสดงเวลาที่ผ่านไป (นับจากตอนกด Apply)", "Show elapsed time (from Apply)";
    button_label => "ข้อความบนปุ่ม", "Label";
    button_url => "URL (https://)", "URL (https://)";
    add_button => "+ เพิ่มปุ่ม", "+ Add button";
    remove => "เอาออก", "Remove";
    buttons_max => "ใส่ได้สูงสุด 2 ปุ่ม", "Maximum of 2 buttons";
    buttons_hint => "ปุ่มจะแสดงให้คนอื่นเห็นเท่านั้น คุณจะไม่เห็นปุ่มบนโปรไฟล์ตัวเอง", "Buttons are shown to other people only, not on your own profile.";

    preview => "PREVIEW", "PREVIEW";
    preview_disclaimer => "ตัวอย่างจำลองเท่านั้น ไม่ใช่โปรไฟล์ Discord จริง", "Mock-up only. This is not your real Discord profile.";
    preview_you => "ชื่อผู้ใช้ของคุณ", "Your name";
    preview_app_name => "ชื่อแอปพลิเคชัน", "Application name";
    preview_empty => "ยังไม่มีข้อมูลกิจกรรม", "No activity details yet";
    elapsed => "ผ่านไป", "elapsed";
    type_playing => "กำลังเล่น", "Playing";
    type_listening => "กำลังฟัง", "Listening to";
    type_watching => "กำลังดู", "Watching";
    type_competing => "กำลังแข่งขันใน", "Competing in";
    type_name_playing => "Playing (เล่น)", "Playing";
    type_name_listening => "Listening (ฟัง)", "Listening";
    type_name_watching => "Watching (ดู)", "Watching";
    type_name_competing => "Competing (แข่งขัน)", "Competing";

    apply => "Apply", "Apply";
    clear => "Clear", "Clear";
    connect => "เชื่อมต่อ", "Connect";
    settings => "ตั้งค่า", "Settings";
    current_profile => "โปรไฟล์", "Profile";
    none => "—", "—";
    status_idle => "ยังไม่เชื่อมต่อ", "Not connected";
    status_connected => "เชื่อมต่อ Discord แล้ว", "Discord connected";
    status_disconnected => "ไม่ได้เชื่อมต่อ", "Disconnected";
    status_working => "กำลังทำงาน…", "Working…";
    live_now => "กำลังแสดง", "Live";
    live_outdated => "แก้ไขหลัง Apply แล้ว กด Apply อีกครั้งเพื่ออัปเดต", "Edited since Apply: press Apply to update";

    saved => "บันทึกแล้ว", "Saved";
    unsaved => "ยังไม่บันทึก", "Unsaved changes";
    save_failed => "บันทึกไม่สำเร็จ", "Save failed";
    ipc => "IPC", "IPC";
    last_error => "ข้อผิดพลาดล่าสุด", "Last error";
    last_update => "อัปเดตล่าสุด", "Last update";
    dismiss => "ปิดข้อความ", "Dismiss";

    settings_title => "ตั้งค่า", "Settings";
    application_id => "Discord Application ID", "Discord Application ID";
    application_id_hint => "คัดลอกจาก Discord Developer Portal → แอปของคุณ → General Information → Application ID (ไม่ใช่ข้อมูลลับ)", "Copy it from Discord Developer Portal → your app → General Information → Application ID (not a secret).";
    start_with_windows => "เปิดพร้อม Windows", "Start with Windows";
    start_with_last => "เปิดแอปแล้ว Apply โปรไฟล์ล่าสุดอัตโนมัติ", "Apply the last selected profile on start";
    minimize_to_tray => "กดปิดหน้าต่างแล้วย่อไปที่ system tray", "Minimize to tray when closing the window";
    discord_target => "ส่งสถานะไปที่", "Send activity to";
    target_all => "ทุก Discord ที่เปิดอยู่", "Every running Discord";
    target_first => "เฉพาะ Discord ตัวแรกที่เจอ", "First Discord found only";
    target_hint => "มีผลตอนกด Apply ครั้งถัดไป ใช้เมื่อเปิด Discord หลายตัว (Stable / PTB / Canary หรือหลายหน้าต่างโปรแกรม)", "Takes effect on the next Apply. For several Discord clients (Stable / PTB / Canary or extra instances).";
    language => "ภาษา", "Language";
    theme_label => "ธีม", "Theme";
    theme_light => "สว่าง", "Light";
    theme_dark => "มืด", "Dark";
    accent => "สีธีม", "Accent colour";
    accounts_title => "บัญชี Discord ที่เจอ", "Discord accounts found";
    accounts_hint => "เปิด Discord หลายบัญชีพร้อมกัน แล้วกด Connect เพื่อให้แอปเห็นแต่ละบัญชี จากนั้นเลือกได้ว่าบัญชีไหนโชว์โปรไฟล์ไหน", "Run several Discord accounts, press Connect so the app can see each one, then choose what each shows.";
    accounts_empty => "ยังไม่เจอบัญชี: เปิด Discord แล้วกด Connect", "No accounts yet: start Discord and press Connect.";
    account_follow => "ตามโปรไฟล์ที่ Apply", "Follow applied profile";
    account_off => "ไม่แสดงอะไร", "Show nothing";
    account_pin_prefix => "ตายตัว: ", "Always: ";
    account_online => "ออนไลน์", "online";
    account_offline => "ไม่ได้เชื่อมต่อ", "not connected";
    account_forget => "ลืมบัญชีนี้", "Forget this account";

    auto_button => "⚡ อัตโนมัติ", "⚡ Auto";
    auto_title => "สลับโปรไฟล์อัตโนมัติตามแอปที่เปิด", "Auto-switch profile by running app";
    auto_enable => "เปิดการสลับอัตโนมัติ", "Enable auto-switch";
    auto_privacy => "อ่านเฉพาะชื่อโปรเซสในเครื่อง ไม่บันทึก ไม่ส่งออก และปิดไว้เป็นค่าเริ่มต้น", "Reads only process names, locally. Nothing is stored or sent. Off by default.";
    auto_hint => "กฎบนสุดที่ตรงชนะ · ปิดแอปแล้วกลับไปโปรไฟล์ที่ Apply เอง (หรือ Clear) · คั่นหลายชื่อด้วย | · ใช้ * ได้", "First match wins · closing the app restores your manual profile (or clears) · separate names with | · * is a wildcard";
    auto_no_rules => "ยังไม่มีกฎ กด “+ เพิ่มกฎ” หรือ “เพิ่มชุดโปรไฟล์ dev”", "No rules yet. Press “+ Add rule” or “Add dev pack”.";
    auto_add_rule => "+ เพิ่มกฎ", "+ Add rule";
    auto_add_pack => "เพิ่มชุดโปรไฟล์ dev", "Add dev pack";
    auto_pack_added => "เพิ่มโปรไฟล์ใหม่ {n} รายการ", "{n} new profiles added";
    auto_pack_none => "มีชุด dev ครบแล้ว", "Dev pack is already complete";
    auto_pattern_hint => "ชื่อโปรเซส เช่น Code.exe", "Process name, e.g. Code.exe";
    auto_pick => "จากแอปที่เปิดอยู่", "From running apps";
    auto_pick_empty => "ยังไม่มีรายการ (เปิดการสลับอัตโนมัติก่อน)", "Nothing yet (enable auto-switch first)";
    auto_running_now => "ตรงอยู่ตอนนี้", "Matching now";
    auto_rule_enabled => "เปิดใช้กฎนี้", "Rule enabled";
    auto_on_tag => "AUTO", "AUTO";

    config_file => "ไฟล์ตั้งค่า", "Config file";
    use_now_playing => "ใช้ข้อมูลเพลงที่กำลังเล่น", "Use the song playing now";
    now_playing_hint => "ใส่ {title} {artist} {album} {cover} {lyric} ในช่องข้อความ/รูป แล้วจะถูกแทนด้วยเพลงที่เล่นอยู่ และมีแถบความคืบหน้า (ใช้ประเภท Listening จะสวยที่สุด)", "Put {title} {artist} {album} {cover} {lyric} in the text/image fields; they are replaced by the current song, with a progress bar (type Listening looks best).";
    music_button => "♪ เพลง", "♪ Music";
    music_title => "เพลงที่กำลังเล่น", "Now playing";
    music_none => "ไม่พบเพลงที่เล่นอยู่", "No song playing";
    music_unsupported => "อ่านเพลงได้เฉพาะบน Windows", "Reading the song works on Windows only";
    music_paused => "หยุดชั่วคราว", "Paused";
    music_source => "อ่านเพลงจากแอปที่ชื่อมีคำว่า (เว้นว่าง = ทุกแอป)", "Read songs from apps whose name contains (empty = any app)";
    music_lookup_cover => "ค้นหาปกอัลบั้มออนไลน์ (iTunes)", "Look up album cover online (iTunes)";
    music_lookup_lyrics => "ค้นหาเนื้อเพลงออนไลน์ (LRCLIB)", "Look up lyrics online (LRCLIB)";
    music_privacy => "การอ่านเพลงทำในเครื่อง ส่วนสองตัวเลือกด้านบน (ปิดไว้เป็นค่าเริ่มต้น) จะส่ง “ชื่อเพลง + ศิลปิน” (เนื้อเพลงส่งอัลบั้มและความยาวด้วย) ไปที่บริการนั้นเท่านั้น ไม่ส่งข้อมูลอื่นหรือบัญชี", "Reading the song is local. The two options above (off by default) send only the song title + artist (lyrics also album and length) to that service, nothing else and no account data.";
    music_lyrics_loading => "กำลังค้นหาเนื้อเพลง…", "Looking for lyrics…";
    music_lyrics_none => "ไม่พบเนื้อเพลงที่ซิงก์เวลา", "No synced lyrics found";
    music_lyrics_off => "เปิด “ค้นหาเนื้อเพลงออนไลน์” เพื่อดูเนื้อเพลงที่นี่", "Turn on “Look up lyrics online” to see lyrics here";
    music_cover_ok => "พบปกอัลบั้มแล้ว", "Album cover found";
    music_cover_none => "ยังไม่พบปกอัลบั้ม", "No album cover found";
    music_sample_title => "ชื่อเพลง", "Song title";
    music_sample_artist => "ศิลปิน", "Artist";
    update_title => "อัปเดตโปรแกรม", "Updates";
    update_current => "เวอร์ชันปัจจุบัน", "Current version";
    update_check => "ตรวจสอบอัปเดตจาก GitHub", "Check GitHub for updates";
    update_checking => "กำลังตรวจสอบ…", "Checking…";
    update_latest => "เป็นเวอร์ชันล่าสุดแล้ว", "You are up to date";
    update_available => "มีเวอร์ชันใหม่", "New version available";
    update_download => "ดาวน์โหลด", "Download";
    update_downloading => "กำลังดาวน์โหลด…", "Downloading…";
    update_no_exe => "รุ่นนี้ไม่มีไฟล์ .exe แนบมา", "This release has no .exe attached";
    update_failed => "ตรวจสอบ/ดาวน์โหลดไม่สำเร็จ", "Update failed";
    update_pending => "พบไฟล์อัปเดตในโฟลเดอร์ update", "Update file found in the update folder";
    update_install => "ติดตั้งและรีสตาร์ท", "Install and restart";
    update_install_failed => "ติดตั้งไม่สำเร็จ", "Install failed";
    update_hint => "กดเองเท่านั้น ไม่ตรวจเองอัตโนมัติ (ติดต่อ api.github.com แค่ตอนกด) หรือจะวางไฟล์ .exe ใหม่ในโฟลเดอร์ update ข้างโปรแกรมก็ได้", "Only when you press it, never automatic (contacts api.github.com only then). Or drop a new .exe into the update folder next to the app.";
    update_repo => "ที่เก็บ GitHub (owner/ชื่อ)", "GitHub repository (owner/name)";
    use_editor => "แสดงไฟล์/โปรเจกต์ที่เปิดใน VS Code", "Show the file/project open in VS Code";
    editor_hint => "ใส่ {file} {workspace} {lang} ในช่องข้อความ/รูป เช่น Details = In {workspace}, State = Working on {file}, รูปใหญ่ = {lang} (อ่านจากชื่อหน้าต่างในเครื่อง) ถ้าลง extension ของเรา (โฟลเดอร์ vscode-extension) จะใช้ {line} {col} {problems} {errors} {warnings} ได้ด้วย ชื่อไฟล์จะแสดงบนโปรไฟล์ Discord ของคุณ", "Put {file} {workspace} {lang} in text/image fields, e.g. Details = In {workspace}, State = Working on {file}, large image = {lang} (read from the window title locally). With our optional extension (vscode-extension folder) you can also use {line} {col} {problems} {errors} {warnings}. The file name will be visible on your Discord profile.";
    elapsed_start_at => "เริ่มนับที่", "Start counting at";
    elapsed_start_hint => "ตั้งให้เวลาเริ่มที่ค่านี้ตอนกด Apply เช่น 00:01:40 (เหมือนเล่นมาแล้ว 1 นาที 40 วิ)", "The timer starts at this value when you press Apply, e.g. 00:01:40.";
    editor_filter => "อ่านชื่อไฟล์จากโปรแกรมที่ชื่อ .exe มีคำว่า", "Read file names from programs whose .exe name contains";
    copy_report => "คัดลอกรายงานปัญหา", "Copy problem report";
    copy_report_hint => "คัดลอกเวอร์ชัน สถานะ และ log ล่าสุดไปคลิปบอร์ด (ไม่มี Application ID ชื่อบัญชี หรือชื่อแอปที่เปิด) ส่งต่อเองเมื่อต้องการ", "Copies version, status and recent log to the clipboard (no Application ID, account names or running apps). Share it yourself if you want help.";
    toast_report_copied => "คัดลอกรายงานแล้ว", "Report copied";
    open_folder => "เปิดโฟลเดอร์", "Open folder";
    close => "ปิด", "Close";
    windows_only => "ใช้ได้บน Windows เท่านั้น", "Windows only";
    tray_unavailable => "System tray ไม่พร้อมใช้งานบนระบบนี้", "System tray is not available on this system";
    no_token_note => "แอปนี้ไม่เคยขอหรือเก็บ token ของบัญชี Discord", "This app never asks for or stores a Discord account token.";

    confirm_delete_title => "ลบโปรไฟล์?", "Delete profile?";
    confirm_delete_body => "ลบ “{name}” ถาวร ย้อนกลับไม่ได้", "“{name}” will be deleted permanently.";
    confirm_delete_button => "ลบ “{name}”", "Delete “{name}”";
    cancel => "ยกเลิก", "Cancel";

    tray_show_hide => "แสดง / ซ่อนหน้าต่าง", "Show / hide window";
    tray_profiles => "เลือกโปรไฟล์และ Apply", "Select profile and apply";
    tray_apply => "Apply โปรไฟล์ที่เลือก", "Apply selected profile";
    tray_clear => "Clear Activity", "Clear activity";
    tray_quit => "ออกจากโปรแกรม", "Quit";
    quit => "ออก", "Quit";

    err_required => "จำเป็นต้องกรอก", "Required";
    err_too_short => "อย่างน้อย {n} ตัวอักษร", "At least {n} characters";
    err_too_long => "ไม่เกิน {n} ตัวอักษร", "At most {n} characters";
    err_app_id_digits => "ต้องเป็นตัวเลขเท่านั้น", "Digits only";
    err_app_id_length => "ต้องเป็นตัวเลข 17–20 หลัก", "Must be 17–20 digits";
    err_url_scheme => "ต้องขึ้นต้นด้วย https://", "Must start with https://";
    err_url_invalid => "URL ไม่ถูกต้อง", "Not a valid URL";
    err_control => "มีอักขระที่ใช้ไม่ได้", "Contains characters that are not allowed";
    err_too_many_buttons => "ใส่ปุ่มได้สูงสุด {n} ปุ่ม", "At most {n} buttons";
    err_not_found => "ไม่พบโปรไฟล์", "Profile not found";
    warn_tooltip_no_image => "จะไม่แสดง เพราะยังไม่มีรูป", "Not shown without an image";
    err_invalid_fields => "แก้ไขช่องที่มีข้อผิดพลาด {n} ช่องก่อน Apply", "Fix {n} invalid field(s) before applying";

    blocked_no_profile => "ยังไม่ได้เลือกโปรไฟล์", "No profile selected";
    blocked_disabled => "โปรไฟล์นี้ถูกปิดใช้งาน", "This profile is disabled";
    blocked_app_id => "ตั้งค่า Discord Application ID ให้ถูกต้องก่อน (ตั้งค่า)", "Set a valid Discord Application ID first (Settings)";

    ipc_not_running => "ไม่พบ Discord Desktop: เปิดโปรแกรม Discord แล้วลองอีกครั้ง", "Discord Desktop is not running: start Discord and try again";
    ipc_closed => "Discord ปิดการเชื่อมต่อ", "Discord closed the connection";
    ipc_invalid_client => "Discord ไม่รู้จัก Application ID นี้: ตรวจสอบในหน้าตั้งค่า", "Discord does not recognise this Application ID: check Settings";
    ipc_rejected => "Discord ปฏิเสธคำขอ", "Discord rejected the request";
    ipc_io => "การเชื่อมต่อกับ Discord ขาด", "Lost the connection to Discord";
    ipc_protocol => "Discord ตอบกลับในรูปแบบที่ไม่คาดไว้", "Unexpected reply from Discord";
    ipc_not_connected => "ยังไม่ได้เชื่อมต่อ Discord", "Not connected to Discord";
    op_connect => "เชื่อมต่อ", "Connect";
    op_apply => "Apply", "Apply";
    op_clear => "Clear", "Clear";
    autostart_failed => "ตั้งค่าเปิดพร้อม Windows ไม่สำเร็จ", "Could not change Start with Windows";

    notice_first_run => "สร้างไฟล์ตั้งค่าพร้อมโปรไฟล์ตัวอย่างแล้ว", "Created a config file with starter profiles";
    notice_corrupt => "ไฟล์ตั้งค่าเสีย จึงใช้ค่าเริ่มต้น (สำรองไฟล์เดิมไว้แล้ว)", "Config file was unreadable; defaults loaded (old file backed up)";
    notice_migrated => "อัปเกรดไฟล์ตั้งค่าจากเวอร์ชัน {n} แล้ว", "Upgraded config from version {n}";
    notice_newer => "ไฟล์ตั้งค่ามาจากเวอร์ชันใหม่กว่า ({n}) เก็บสำเนาไว้แล้ว", "Config is from a newer version ({n}); a copy was kept";
    notice_repaired => "ซ่อมแซมไฟล์ตั้งค่าบางส่วน (ดูรายละเอียดใน log)", "Parts of the config were repaired (see log)";
}

pub fn strings(lang: Language) -> &'static Strings {
    match lang {
        Language::Thai => &TH,
        Language::English => &EN,
    }
}

fn with_n(template: &str, n: impl std::fmt::Display) -> String {
    template.replace("{n}", &n.to_string())
}

pub fn with_name(template: &str, name: &str) -> String {
    template.replace("{name}", name)
}

pub fn activity_type_name(s: &Strings, t: ActivityType) -> &'static str {
    match t {
        ActivityType::Playing => s.type_name_playing,
        ActivityType::Listening => s.type_name_listening,
        ActivityType::Watching => s.type_name_watching,
        ActivityType::Competing => s.type_name_competing,
    }
}

/// Header line in the preview card, e.g. "Playing".
pub fn activity_type_verb(s: &Strings, t: ActivityType) -> &'static str {
    match t {
        ActivityType::Playing => s.type_playing,
        ActivityType::Listening => s.type_listening,
        ActivityType::Watching => s.type_watching,
        ActivityType::Competing => s.type_competing,
    }
}

pub fn issue_text(s: &Strings, issue: &Issue) -> String {
    match issue {
        Issue::Required => s.err_required.into(),
        Issue::TooShort { min } => with_n(s.err_too_short, min),
        Issue::TooLong { max } => with_n(s.err_too_long, max),
        Issue::ApplicationIdNotNumeric => s.err_app_id_digits.into(),
        Issue::ApplicationIdLength => s.err_app_id_length.into(),
        Issue::UrlUnsafeScheme => s.err_url_scheme.into(),
        Issue::UrlInvalid => s.err_url_invalid.into(),
        Issue::ContainsControlCharacters => s.err_control.into(),
        Issue::TooManyButtons { max } => with_n(s.err_too_many_buttons, max),
        Issue::ProfileNotFound => s.err_not_found.into(),
        Issue::TooltipWithoutImage => s.warn_tooltip_no_image.into(),
    }
}

pub fn field_name(s: &Strings, f: Field) -> String {
    match f {
        Field::ApplicationId => s.application_id.into(),
        Field::ProfileName => s.profile_name.into(),
        Field::ActivityName => s.activity_name.into(),
        Field::Details => s.details.into(),
        Field::State => s.state.into(),
        Field::LargeImageKey => s.large_image_key.into(),
        Field::LargeImageText => s.large_image_text.into(),
        Field::SmallImageKey => s.small_image_key.into(),
        Field::SmallImageText => s.small_image_text.into(),
        Field::Buttons => s.section_buttons.into(),
        Field::ButtonLabel(i) => format!("{} {} – {}", s.section_buttons, i + 1, s.button_label),
        Field::ButtonUrl(i) => format!("{} {} – URL", s.section_buttons, i + 1),
    }
}

pub fn ipc_error_text(s: &Strings, e: &IpcError) -> String {
    match e {
        IpcError::DiscordNotRunning => s.ipc_not_running.into(),
        IpcError::Closed { code: 4000, .. } => s.ipc_invalid_client.into(),
        IpcError::Closed { code, message } => format!("{} ({code}: {message})", s.ipc_closed),
        IpcError::Rejected { code, message } => format!("{} ({code}: {message})", s.ipc_rejected),
        IpcError::Io(m) => format!("{} ({m})", s.ipc_io),
        IpcError::Protocol(m) => format!("{} ({m})", s.ipc_protocol),
        IpcError::NotConnected => s.ipc_not_connected.into(),
    }
}

pub fn op_name(s: &Strings, op: IpcOp) -> &'static str {
    match op {
        IpcOp::Connect => s.op_connect,
        IpcOp::Apply => s.op_apply,
        IpcOp::Clear => s.op_clear,
    }
}

pub fn blocked_text(s: &Strings, b: &ApplyBlocked) -> String {
    match b {
        ApplyBlocked::NoProfileSelected => s.blocked_no_profile.into(),
        ApplyBlocked::ProfileDisabled => s.blocked_disabled.into(),
        ApplyBlocked::ApplicationId(issue) => {
            format!("{} – {}", s.blocked_app_id, issue_text(s, issue))
        }
        ApplyBlocked::InvalidProfile(issues) => with_n(s.err_invalid_fields, issues.len()),
    }
}

pub fn app_error_text(s: &Strings, e: &AppError) -> String {
    match e {
        AppError::Ipc { op, error } => format!("{}: {}", op_name(s, *op), ipc_error_text(s, error)),
        AppError::Save(m) => format!("{}: {m}", s.save_failed),
        AppError::Blocked(b) => blocked_text(s, b),
        AppError::Autostart(m) => format!("{}: {m}", s.autostart_failed),
    }
}

pub fn notice_text(s: &Strings, n: &LoadNotice) -> String {
    match n {
        LoadNotice::FirstRun => s.notice_first_run.into(),
        LoadNotice::Corrupt { .. } => s.notice_corrupt.into(),
        LoadNotice::Migrated { from } => with_n(s.notice_migrated, from),
        LoadNotice::NewerVersion { found, .. } => with_n(s.notice_newer, found),
        LoadNotice::Repaired { .. } => s.notice_repaired.into(),
    }
}

pub fn field_issue_text(s: &Strings, i: &FieldIssue) -> String {
    format!("{}: {}", field_name(s, i.field), issue_text(s, &i.issue))
}
