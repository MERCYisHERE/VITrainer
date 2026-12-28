#include <vise/compat/vicehook_v030.h>
#include <stddef.h>

/* Strict C11 layout and constant verification for ViceHook 0.34.0-compat additions. */
_Static_assert(sizeof(VhRayHit) == 48, "VhRayHit ABI size");
_Static_assert(offsetof(VhRayHit, pos) == 0, "VhRayHit::pos offset");
_Static_assert(offsetof(VhRayHit, normal) == 16, "VhRayHit::normal offset");
_Static_assert(offsetof(VhRayHit, entity) == 32, "VhRayHit::entity offset");

_Static_assert(sizeof(VhBonePose) == 48, "VhBonePose ABI size");
_Static_assert(offsetof(VhBonePose, tag) == 0, "VhBonePose::tag offset");
_Static_assert(offsetof(VhBonePose, flags) == 4, "VhBonePose::flags offset");
_Static_assert(offsetof(VhBonePose, rot) == 8, "VhBonePose::rot offset");
_Static_assert(offsetof(VhBonePose, pos) == 20, "VhBonePose::pos offset");
_Static_assert(offsetof(VhBonePose, scale) == 32, "VhBonePose::scale offset");
_Static_assert(offsetof(VhBonePose, result) == 44, "VhBonePose::result offset");

_Static_assert(VH_PADMASK_LT == 0x10000u, "VH_PADMASK_LT");
_Static_assert(VH_PADMASK_RT == 0x20000u, "VH_PADMASK_RT");
_Static_assert(VH_PADMASK_LEFT_STICK == 0x40000u, "VH_PADMASK_LEFT_STICK");
_Static_assert(VH_PADMASK_RIGHT_STICK == 0x80000u, "VH_PADMASK_RIGHT_STICK");

_Static_assert(VH_RAY_ALL == -1, "VH_RAY_ALL");
_Static_assert(VH_RAY_GLASS_STOPS == 4, "VH_RAY_GLASS_STOPS");
_Static_assert(VH_RAY_THROUGH_GLASS == 7, "VH_RAY_THROUGH_GLASS");

_Static_assert(VH_BONE_ROTATION == 1, "VH_BONE_ROTATION");
_Static_assert(VH_BONE_TRANSFORM == 2, "VH_BONE_TRANSFORM");
_Static_assert(VH_BONE_CLEAR == 4, "VH_BONE_CLEAR");

_Static_assert(VH_STATE_LOADING == 1u, "VH_STATE_LOADING");
_Static_assert(VH_STATE_FADED_OUT == 2u, "VH_STATE_FADED_OUT");
_Static_assert(VH_STATE_FADING == 4u, "VH_STATE_FADING");
_Static_assert(VH_STATE_MAP == 8u, "VH_STATE_MAP");
_Static_assert(VH_STATE_PAUSE_MENU == 16u, "VH_STATE_PAUSE_MENU");
_Static_assert(VH_STATE_PAUSED == 32u, "VH_STATE_PAUSED");
_Static_assert(VH_STATE_SWITCHING == 64u, "VH_STATE_SWITCHING");
_Static_assert(VH_STATE_CUTSCENE == 128u, "VH_STATE_CUTSCENE");
_Static_assert(VH_STATE_DEAD == 256u, "VH_STATE_DEAD");
_Static_assert(VH_STATE_SHOP_MENU == 512u, "VH_STATE_SHOP_MENU");
_Static_assert(VH_STATE_PHONE == 1024u, "VH_STATE_PHONE");
_Static_assert(VH_STATE_MENU == 2048u, "VH_STATE_MENU");
_Static_assert(VH_STATE_NOT_READY == 0x80000000u, "VH_STATE_NOT_READY");

_Static_assert(VH_PLUGIN_SET_ASIDE == 0x20564803u, "VH_PLUGIN_SET_ASIDE");
_Static_assert(VH_PLUGIN_HELD == 0x20564804u, "VH_PLUGIN_HELD");

_Static_assert(VH_SAVES_OFF == -1, "VH_SAVES_OFF");
_Static_assert(VH_SAVES_IDLE == 0, "VH_SAVES_IDLE");
_Static_assert(VH_SAVES_BUSY == 1, "VH_SAVES_BUSY");
_Static_assert(VH_SAVES_PENDING == 2, "VH_SAVES_PENDING");
_Static_assert(VH_SAVES_FINISHING == 3, "VH_SAVES_FINISHING");
_Static_assert(VH_SAVES_ASKING == 4, "VH_SAVES_ASKING");

/* Strict C11 prototype verification for all 32 new ViceHook 0.34.0-compat exports. */
typedef int      (*vh_capture_screen_fn)(const char*, BOOL);
typedef int      (*vh_capture_screen_state_fn)(int);
typedef float    (*vh_get_text_height_fn)(const char*, float, int);
typedef BOOL     (*vh_key_is_down_fn)(int);
typedef BOOL     (*vh_hold_gamepad_fn)(HMODULE, const char*, uint32_t);
typedef BOOL     (*vh_world_to_screen_fn)(const Vector3*, float*, float*);
typedef int      (*vh_world_get_near_fn)(int, const Vector3*, float, Entity*, int);
typedef int      (*vh_raycast_fn)(const Vector3*, const Vector3*, int, Entity, int, VhRayHit*);
typedef int      (*vh_ped_bones_set_fn)(Ped, VhBonePose*, int, int);
typedef uint32_t (*vh_game_state_fn)(uint32_t*);
typedef int      (*vh_cfg_get_int_fn)(const char*, const char*, int);
typedef float    (*vh_cfg_get_float_fn)(const char*, const char*, float);
typedef BOOL     (*vh_cfg_get_bool_fn)(const char*, const char*, BOOL);
typedef int      (*vh_cfg_get_str_fn)(const char*, const char*, const char*, char*, int);
typedef BOOL     (*vh_cfg_set_fn)(const char*, const char*, const char*);
typedef int      (*vh_cfg_version_fn)(void);
typedef BOOL     (*vh_mod_log_fn)(const char*);
typedef int      (*vh_cfg_get_str_in_fn)(const char*, const char*, const char*, const char*, char*, int);
typedef BOOL     (*vh_cfg_set_in_fn)(const char*, const char*, const char*, const char*);
typedef int      (*vh_cfg_version_in_fn)(const char*);
typedef BOOL     (*vh_mod_log_in_fn)(const char*, const char*);
typedef BOOL     (*vh_phone_app_badge_fn)(uint32_t, BOOL);
typedef int      (*vh_get_mod_aside_fn)(const char*, char*, int);
typedef int      (*vh_turn_plugin_on_fn)(const char*);
typedef BOOL     (*vh_hold_pause_save_fn)(DWORD, const char*);
typedef int      (*vh_pause_saves_refused_fn)(void);
typedef int      (*vh_saves_state_fn)(void);
typedef int      (*vh_saves_info_fn)(char*, int);
typedef int      (*vh_saves_list_fn)(char*, int);
typedef int      (*vh_saves_backup_fn)(void);
typedef int      (*vh_saves_restore_fn)(const char*);
typedef int      (*vh_saves_cancel_fn)(void);

_Static_assert(_Generic((&captureScreen), vh_capture_screen_fn: 1, default: 0), "captureScreen");
_Static_assert(_Generic((&captureScreenState), vh_capture_screen_state_fn: 1, default: 0), "captureScreenState");
_Static_assert(_Generic((&getTextHeight), vh_get_text_height_fn: 1, default: 0), "getTextHeight");
_Static_assert(_Generic((&keyIsDown), vh_key_is_down_fn: 1, default: 0), "keyIsDown");
_Static_assert(_Generic((&holdGamePad), vh_hold_gamepad_fn: 1, default: 0), "holdGamePad");
_Static_assert(_Generic((&worldToScreen), vh_world_to_screen_fn: 1, default: 0), "worldToScreen");
_Static_assert(_Generic((&worldGetNear), vh_world_get_near_fn: 1, default: 0), "worldGetNear");
_Static_assert(_Generic((&raycast), vh_raycast_fn: 1, default: 0), "raycast");
_Static_assert(_Generic((&pedBonesSet), vh_ped_bones_set_fn: 1, default: 0), "pedBonesSet");
_Static_assert(_Generic((&gameState), vh_game_state_fn: 1, default: 0), "gameState");
_Static_assert(_Generic((&configGetInt), vh_cfg_get_int_fn: 1, default: 0), "configGetInt");
_Static_assert(_Generic((&configGetFloat), vh_cfg_get_float_fn: 1, default: 0), "configGetFloat");
_Static_assert(_Generic((&configGetBool), vh_cfg_get_bool_fn: 1, default: 0), "configGetBool");
_Static_assert(_Generic((&configGetString), vh_cfg_get_str_fn: 1, default: 0), "configGetString");
_Static_assert(_Generic((&configSet), vh_cfg_set_fn: 1, default: 0), "configSet");
_Static_assert(_Generic((&configVersion), vh_cfg_version_fn: 1, default: 0), "configVersion");
_Static_assert(_Generic((&modLog), vh_mod_log_fn: 1, default: 0), "modLog");
_Static_assert(_Generic((&configGetStringIn), vh_cfg_get_str_in_fn: 1, default: 0), "configGetStringIn");
_Static_assert(_Generic((&configSetIn), vh_cfg_set_in_fn: 1, default: 0), "configSetIn");
_Static_assert(_Generic((&configVersionIn), vh_cfg_version_in_fn: 1, default: 0), "configVersionIn");
_Static_assert(_Generic((&modLogIn), vh_mod_log_in_fn: 1, default: 0), "modLogIn");
_Static_assert(_Generic((&phoneAppBadge), vh_phone_app_badge_fn: 1, default: 0), "phoneAppBadge");
_Static_assert(_Generic((&getModAside), vh_get_mod_aside_fn: 1, default: 0), "getModAside");
_Static_assert(_Generic((&turnPluginOn), vh_turn_plugin_on_fn: 1, default: 0), "turnPluginOn");
_Static_assert(_Generic((&holdPauseSave), vh_hold_pause_save_fn: 1, default: 0), "holdPauseSave");
_Static_assert(_Generic((&pauseSavesRefused), vh_pause_saves_refused_fn: 1, default: 0), "pauseSavesRefused");
_Static_assert(_Generic((&savesState), vh_saves_state_fn: 1, default: 0), "savesState");
_Static_assert(_Generic((&savesInfo), vh_saves_info_fn: 1, default: 0), "savesInfo");
_Static_assert(_Generic((&savesList), vh_saves_list_fn: 1, default: 0), "savesList");
_Static_assert(_Generic((&savesBackup), vh_saves_backup_fn: 1, default: 0), "savesBackup");
_Static_assert(_Generic((&savesRestore), vh_saves_restore_fn: 1, default: 0), "savesRestore");
_Static_assert(_Generic((&savesCancel), vh_saves_cancel_fn: 1, default: 0), "savesCancel");

/* Strict C11 layout, constant and prototype checks for all 41 parity exports (@316..@356). */
_Static_assert(VH_PART_RIM_SIZE == 0x3D37E0DFu, "VH_PART_RIM_SIZE");
_Static_assert(VH_PART_WHEEL_SIZE == 0x50A76E0Eu, "VH_PART_WHEEL_SIZE");
_Static_assert(VH_PART_WHEEL_WIDTH == 0x96BEECA0u, "VH_PART_WHEEL_WIDTH");

_Static_assert(sizeof(VhAmmo) == 16, "VhAmmo size");
_Static_assert(offsetof(VhAmmo, weapon) == 0, "VhAmmo::weapon");
_Static_assert(offsetof(VhAmmo, magazineSize) == 4, "VhAmmo::magazineSize");
_Static_assert(offsetof(VhAmmo, rounds) == 8, "VhAmmo::rounds");
_Static_assert(offsetof(VhAmmo, total) == 12, "VhAmmo::total");

_Static_assert(sizeof(VhWheel) == 20, "VhWheel size");
_Static_assert(offsetof(VhWheel, radius) == 0, "VhWheel::radius");
_Static_assert(offsetof(VhWheel, rotationSpeed) == 4, "VhWheel::rotationSpeed");
_Static_assert(offsetof(VhWheel, load) == 8, "VhWheel::load");
_Static_assert(offsetof(VhWheel, driveShare) == 12, "VhWheel::driveShare");
_Static_assert(offsetof(VhWheel, driven) == 16, "VhWheel::driven");

_Static_assert(sizeof(VhUpdate) == 516, "VhUpdate size");
_Static_assert(offsetof(VhUpdate, name) == 0, "VhUpdate::name");
_Static_assert(offsetof(VhUpdate, current) == 64, "VhUpdate::current");
_Static_assert(offsetof(VhUpdate, latest) == 88, "VhUpdate::latest");
_Static_assert(offsetof(VhUpdate, newer) == 112, "VhUpdate::newer");
_Static_assert(offsetof(VhUpdate, answered) == 116, "VhUpdate::answered");
_Static_assert(offsetof(VhUpdate, file) == 120, "VhUpdate::file");
_Static_assert(offsetof(VhUpdate, sha256) == 248, "VhUpdate::sha256");
_Static_assert(offsetof(VhUpdate, url) == 313, "VhUpdate::url");

_Static_assert(sizeof(VhWornPiece) == 8, "VhWornPiece size");
_Static_assert(offsetof(VhWornPiece, item) == 0, "VhWornPiece::item");
_Static_assert(offsetof(VhWornPiece, category) == 4, "VhWornPiece::category");

_Static_assert(sizeof(VhWornKey) == 24, "VhWornKey size");
_Static_assert(offsetof(VhWornKey, item) == 0, "VhWornKey::item");
_Static_assert(offsetof(VhWornKey, category) == 4, "VhWornKey::category");
_Static_assert(offsetof(VhWornKey, key) == 8, "VhWornKey::key");
_Static_assert(offsetof(VhWornKey, hasKey) == 20, "VhWornKey::hasKey");

_Static_assert(sizeof(VhBodyControl) == 8, "VhBodyControl size");
_Static_assert(offsetof(VhBodyControl, id) == 0, "VhBodyControl::id");
_Static_assert(offsetof(VhBodyControl, value) == 4, "VhBodyControl::value");

_Static_assert(sizeof(VhPhoneContact) == 24, "VhPhoneContact size");
_Static_assert(offsetof(VhPhoneContact, contact) == 0, "VhPhoneContact::contact");
_Static_assert(offsetof(VhPhoneContact, simCount) == 4, "VhPhoneContact::simCount");
_Static_assert(offsetof(VhPhoneContact, sims) == 8, "VhPhoneContact::sims");

_Static_assert(sizeof(VhPhoneSim) == 12, "VhPhoneSim size");
_Static_assert(offsetof(VhPhoneSim, sim) == 0, "VhPhoneSim::sim");
_Static_assert(offsetof(VhPhoneSim, lead) == 4, "VhPhoneSim::lead");
_Static_assert(offsetof(VhPhoneSim, newest) == 8, "VhPhoneSim::newest");

_Static_assert(VH_CALL_NONE == 0, "VH_CALL_NONE");
_Static_assert(VH_CALL_RINGING == 1, "VH_CALL_RINGING");
_Static_assert(VH_CALL_DIALING == 2, "VH_CALL_DIALING");
_Static_assert(VH_CALL_TALKING == 3, "VH_CALL_TALKING");
_Static_assert(VH_CALL_ENDED == 4, "VH_CALL_ENDED");
_Static_assert(VH_CALL_INCOMING == 1, "VH_CALL_INCOMING");
_Static_assert(VH_CALL_OUTGOING == 2, "VH_CALL_OUTGOING");
_Static_assert(VH_CALL_HEARD == 1, "VH_CALL_HEARD");
_Static_assert(VH_CALL_NOT_ANSWERED == 2, "VH_CALL_NOT_ANSWERED");
_Static_assert(VH_CALL_HUNG_UP == 3, "VH_CALL_HUNG_UP");
_Static_assert(sizeof(VhPhoneCall) == 52, "VhPhoneCall size");
_Static_assert(offsetof(VhPhoneCall, state) == 0, "VhPhoneCall::state");
_Static_assert(offsetof(VhPhoneCall, contact) == 4, "VhPhoneCall::contact");
_Static_assert(offsetof(VhPhoneCall, direction) == 8, "VhPhoneCall::direction");
_Static_assert(offsetof(VhPhoneCall, end) == 12, "VhPhoneCall::end");
_Static_assert(offsetof(VhPhoneCall, set) == 16, "VhPhoneCall::set");
_Static_assert(offsetof(VhPhoneCall, conversation) == 20, "VhPhoneCall::conversation");
_Static_assert(offsetof(VhPhoneCall, handle) == 24, "VhPhoneCall::handle");
_Static_assert(offsetof(VhPhoneCall, phase) == 28, "VhPhoneCall::phase");
_Static_assert(offsetof(VhPhoneCall, flags) == 32, "VhPhoneCall::flags");
_Static_assert(offsetof(VhPhoneCall, reserved) == 36, "VhPhoneCall::reserved");

typedef void (*vh_draw_blur_fn)(float, float, float, float, float, uint32_t);
typedef int  (*vh_catalog_get_fn)(const char*, char*, int);
typedef int  (*vh_catalog_get_error_fn)(char*, int);
typedef BOOL (*vh_vehicle_part_value_fn)(uint32_t, uint32_t, float*);
typedef int  (*vh_thumb_get_fn)(const char*, const char*, int);
typedef int  (*vh_thumb_get_error_fn)(char*, int);
typedef BOOL (*vh_vehicle_siren_traffic_fn)(Vehicle, BOOL);
typedef BOOL (*vh_weapon_stat_get_fn)(uint32_t, const char*, float*);
typedef BOOL (*vh_weapon_stat_set_fn)(uint32_t, const char*, float);
typedef BOOL (*vh_weapon_stat_clear_fn)(uint32_t, const char*);
typedef int  (*vh_ped_ammo_fn)(Ped, VhAmmo*, int);
typedef BOOL (*vh_ped_ammo_set_fn)(Ped, uint32_t, int, int);
typedef BOOL (*vh_award_add_fn)(uint32_t, uint32_t, uint32_t);
typedef BOOL (*vh_award_remove_fn)(uint32_t);
typedef BOOL (*vh_award_has_fn)(uint32_t);
typedef int  (*vh_vehicle_wheels_fn)(Ped, VhWheel*, int);
typedef int  (*vh_updates_state_fn)(void);
typedef void (*vh_updates_answer_fn)(BOOL);
typedef BOOL (*vh_updates_check_fn)(void);
typedef int  (*vh_updates_status_fn)(int*);
typedef int  (*vh_updates_list_fn)(VhUpdate*, int);
typedef int  (*vh_hud_text_card_fn)(const char*, const char*, uint64_t, float, int);
typedef int  (*vh_hud_text_card_status_fn)(int);
typedef BOOL (*vh_hud_text_card_opened_fn)(int);
typedef void (*vh_hud_text_card_clear_fn)(int);
typedef int  (*vh_texture_swap_add_fn)(const char*, uint64_t, uint32_t, uint32_t, const void*);
typedef BOOL (*vh_texture_swap_remove_fn)(int);
typedef int  (*vh_texture_replace_fn)(const char*, uint64_t, const char*);
typedef int  (*vh_texture_swap_reads_fn)(int);
typedef int  (*vh_peds_dressed_fn)(Ped*, int);
typedef int  (*vh_ped_worn_fn)(Ped, VhWornPiece*, int);
typedef BOOL (*vh_ped_worn_remove_fn)(Ped, uint32_t);
typedef BOOL (*vh_ped_worn_remove_categories_fn)(Ped, const uint32_t*, int);
typedef int  (*vh_ped_worn_keys_fn)(Ped, VhWornKey*, int);
typedef BOOL (*vh_ped_worn_equip_fn)(Ped, const uint8_t*);
typedef int  (*vh_ped_body_fn)(Ped, VhBodyControl*, int);
typedef BOOL (*vh_ped_body_set_fn)(Ped, uint32_t, float);
typedef int  (*vh_phone_contacts_fn)(VhPhoneContact*, int);
typedef int  (*vh_phone_sims_fn)(VhPhoneSim*, int);
typedef int  (*vh_phone_sim_threads_fn)(uint32_t, uint32_t*, int);
typedef int  (*vh_phone_call_fn)(VhPhoneCall*);

_Static_assert(_Generic((&drawBlur), vh_draw_blur_fn: 1, default: 0), "drawBlur");
_Static_assert(_Generic((&catalogGet), vh_catalog_get_fn: 1, default: 0), "catalogGet");
_Static_assert(_Generic((&catalogGetError), vh_catalog_get_error_fn: 1, default: 0), "catalogGetError");
_Static_assert(_Generic((&vehiclePartValue), vh_vehicle_part_value_fn: 1, default: 0), "vehiclePartValue");
_Static_assert(_Generic((&thumbGet), vh_thumb_get_fn: 1, default: 0), "thumbGet");
_Static_assert(_Generic((&thumbGetError), vh_thumb_get_error_fn: 1, default: 0), "thumbGetError");
_Static_assert(_Generic((&vehicleSirenTraffic), vh_vehicle_siren_traffic_fn: 1, default: 0), "vehicleSirenTraffic");
_Static_assert(_Generic((&weaponStatGet), vh_weapon_stat_get_fn: 1, default: 0), "weaponStatGet");
_Static_assert(_Generic((&weaponStatSet), vh_weapon_stat_set_fn: 1, default: 0), "weaponStatSet");
_Static_assert(_Generic((&weaponStatClear), vh_weapon_stat_clear_fn: 1, default: 0), "weaponStatClear");
_Static_assert(_Generic((&pedAmmo), vh_ped_ammo_fn: 1, default: 0), "pedAmmo");
_Static_assert(_Generic((&pedAmmoSet), vh_ped_ammo_set_fn: 1, default: 0), "pedAmmoSet");
_Static_assert(_Generic((&awardAdd), vh_award_add_fn: 1, default: 0), "awardAdd");
_Static_assert(_Generic((&awardRemove), vh_award_remove_fn: 1, default: 0), "awardRemove");
_Static_assert(_Generic((&awardHas), vh_award_has_fn: 1, default: 0), "awardHas");
_Static_assert(_Generic((&vehicleWheels), vh_vehicle_wheels_fn: 1, default: 0), "vehicleWheels");
_Static_assert(_Generic((&updatesState), vh_updates_state_fn: 1, default: 0), "updatesState");
_Static_assert(_Generic((&updatesAnswer), vh_updates_answer_fn: 1, default: 0), "updatesAnswer");
_Static_assert(_Generic((&updatesCheck), vh_updates_check_fn: 1, default: 0), "updatesCheck");
_Static_assert(_Generic((&updatesStatus), vh_updates_status_fn: 1, default: 0), "updatesStatus");
_Static_assert(_Generic((&updatesList), vh_updates_list_fn: 1, default: 0), "updatesList");
_Static_assert(_Generic((&hudTextCard), vh_hud_text_card_fn: 1, default: 0), "hudTextCard");
_Static_assert(_Generic((&hudTextCardStatus), vh_hud_text_card_status_fn: 1, default: 0), "hudTextCardStatus");
_Static_assert(_Generic((&hudTextCardOpened), vh_hud_text_card_opened_fn: 1, default: 0), "hudTextCardOpened");
_Static_assert(_Generic((&hudTextCardClear), vh_hud_text_card_clear_fn: 1, default: 0), "hudTextCardClear");
_Static_assert(_Generic((&textureSwapAdd), vh_texture_swap_add_fn: 1, default: 0), "textureSwapAdd");
_Static_assert(_Generic((&textureSwapRemove), vh_texture_swap_remove_fn: 1, default: 0), "textureSwapRemove");
_Static_assert(_Generic((&textureReplace), vh_texture_replace_fn: 1, default: 0), "textureReplace");
_Static_assert(_Generic((&textureSwapReads), vh_texture_swap_reads_fn: 1, default: 0), "textureSwapReads");
_Static_assert(_Generic((&pedsDressed), vh_peds_dressed_fn: 1, default: 0), "pedsDressed");
_Static_assert(_Generic((&pedWorn), vh_ped_worn_fn: 1, default: 0), "pedWorn");
_Static_assert(_Generic((&pedWornRemove), vh_ped_worn_remove_fn: 1, default: 0), "pedWornRemove");
_Static_assert(_Generic((&pedWornRemoveCategories), vh_ped_worn_remove_categories_fn: 1, default: 0), "pedWornRemoveCategories");
_Static_assert(_Generic((&pedWornKeys), vh_ped_worn_keys_fn: 1, default: 0), "pedWornKeys");
_Static_assert(_Generic((&pedWornEquip), vh_ped_worn_equip_fn: 1, default: 0), "pedWornEquip");
_Static_assert(_Generic((&pedBody), vh_ped_body_fn: 1, default: 0), "pedBody");
_Static_assert(_Generic((&pedBodySet), vh_ped_body_set_fn: 1, default: 0), "pedBodySet");
_Static_assert(_Generic((&phoneContacts), vh_phone_contacts_fn: 1, default: 0), "phoneContacts");
_Static_assert(_Generic((&phoneSims), vh_phone_sims_fn: 1, default: 0), "phoneSims");
_Static_assert(_Generic((&phoneSimThreads), vh_phone_sim_threads_fn: 1, default: 0), "phoneSimThreads");
_Static_assert(_Generic((&phoneCall), vh_phone_call_fn: 1, default: 0), "phoneCall");

int vise_vicehook_0340_c11_check(void)
{
    return sizeof(VhRayHit) == 48 && sizeof(VhBonePose) == 48 && sizeof(VhPhoneCall) == 52 &&
           sizeof(VhUpdate) == 516 && VH_SAVES_ASKING == 4;
}
