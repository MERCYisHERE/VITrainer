#!/usr/bin/env python3
"""Build and query a JOAAT32 name dictionary for GTA VI 1.0.2.1 schemas.

Stdlib only. Two hashes are supported:

  joaat32_lower   ASCII A-Z folded, then Jenkins one-at-a-time (RAGE atStringHash)
  joaat32_exact   same mix, no fold (RAGE atLiteralHashValue / parEnumData)

  python tools/joaat_lookup.py build --out <dict.json> [--exe <path>] [--repo <path>] [--extra-dir <path>]
  python tools/joaat_lookup.py resolve --dict <dict.json> <0xHASH-or-json>...

build harvests identifier tokens and path stems, hashes each name both ways,
and writes {"lower", "exact", "stats"}. A unique hit is a string. A collision
is a sorted list of candidates.

resolve prints `0xHHHHHHHH lower=... exact=...` for hash arguments. A JSON
file is annotated in place: each hash field gains `<key>_resolved` when at
least one side hits. Invalid hex is rejected.
"""

from __future__ import annotations

import argparse
import json
import re
import struct
import sys
from pathlib import Path


IDENT_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]{2,96}")
QUALIFIED_RE = re.compile(
    r"\b[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)+\b"
)
PATH_RUN_RE = re.compile(r"[A-Za-z0-9_.:\\/-]{4,180}")
FILENAME_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_-]{1,80}\.[A-Za-z0-9]{1,12}$")
STEM_RE = re.compile(r"^[A-Z][a-z][A-Za-z0-9]{2,46}$")
HASH_RE = re.compile(r"^0[xX]([0-9A-Fa-f]{1,8})$")
SKIP_KEY_RE = re.compile(r"(?i)(rva|offset|mask|addr|proof|size|stride|stamp|image)")

MAX_TOKENS = 1_500_000
VARIANT_PREFIXES = (
    "m_",
    "f",
    "n",
    "b",
    "u",
    "e",
    "C",
    "m_f",
    "m_n",
    "m_b",
    "m_u",
    "m_e",
)
STRIP_PREFIXES = ("m_f", "m_n", "m_b", "m_u", "m_e", "m_", "str", "vec")

REPO_JSON = (
    "docs/re-deep/*.json",
    "profiles/natives.1.0.2.1.json",
)
REPO_TEXT = (
    "plugins/vise-menu/src/weapon_catalog.hpp",
    "plugins/vise-menu/src/leonida_landmarks.hpp",
)

# Canonical RAGE tuning / schema names. Stem expansion adds m_/f/n/b/u/e/C forms.
RAGE_NAMES = """
WitnessInformation Flags CHandlingData CWeaponInfo CWantedData CDispatchOrder
fMass fInitialDriveMaxFlatVel fInitialDragCoeff fPercentSubmerged fDriveBiasFront
nInitialDriveGears fInitialDriveForce fDriveInertia fClutchChangeRateScaleUpShift
fClutchChangeRateScaleDownShift fBrakeForce fBrakeBiasFront fHandBrakeForce
fSteeringLock fTractionCurveMax fTractionCurveMin fTractionCurveLateral
fTractionSpringDeltaMax fLowSpeedTractionLossMult fCamberStiffnesss fTractionBiasFront
fTractionLossMult fSuspensionForce fSuspensionCompDamp fSuspensionReboundDamp
fSuspensionUpperLimit fSuspensionLowerLimit fSuspensionRaise fSuspensionBiasFront
fAntiRollBarForce fAntiRollBarBiasFront fRollCentreHeightFront fRollCentreHeightRear
fCollisionDamageMult fWeaponDamageMult fDeformationDamageMult fEngineDamageMult
fPetrolTankVolume fOilVolume fSeatOffsetDistX fSeatOffsetDistY fSeatOffsetDistZ
nMonetaryValue fDownforceModifier fWeaponDamageScaledToVehHealthMult fPopUpLightRotation
fRocketBoostCapacity fBoostMaxSpeed vecCentreOfMassOffset vecInertiaMultiplier
strModelFlags strHandlingFlags strDamageFlags AIHandling SubHandlingData handlingName
HandlingData CHandlingDataMgr CBaseSubHandlingData CCarHandlingData CBikeHandlingData
CFlyingHandlingData CBoatHandlingData CTrailerHandlingData CSubmarineHandlingData
CTrainHandlingData CSeaPlaneHandlingData CSpecialFlightHandlingData
CVehicleWeaponHandlingData Item Items type value hex enabled
CWeaponInfoMgr CWeaponModelInfo CVehicleWeaponInfo CAmmoInfo CAmmoProjectileInfo
CAmmoThrownInfo CAmmoRocketInfo CAmmoInfoMgr AmmoInfo AmmoType AmmoMax AmmoMax50
AmmoMax100 AmmoMaxMP AmmoMax50MP AmmoMax100MP ClipSize Damage DamageType FireType
WeaponRange WeaponName Model Audio Slot Group WheelSlot Explosion FuseTime Speed
Force Penetration TimeBetweenShots AccuracySpread RecoilShakeHash RecoilRecoveryRate
LockOnRange DamageFallOffRangeMin DamageFallOffRangeMax DamageFallOffModifier
NetworkPlayerDamageModifier NetworkPedDamageModifier NetworkHeadShotPlayerDamageModifier
HeadShotDamageModifierAI HeadShotDamageModifierPlayer ReloadTimeMP ReloadTimeSP
VehicleReloadTime AnimReloadRate BulletsInBatch BatchSpread EffectGroup HudDamage
HudSpeed HudCapacity HudAccuracy HudRange TintSpec AttachPoints Components
BulletBendingNearRadius BulletBendingFarRadius BulletBendingZoomedRadius
InitialRumbleDuration RumbleDuration RumbleIntensity RumbleDamageIntensity
eDamageType UNKNOWN NONE MELEE BULLET BULLET_RUBBER ARROW EXPLOSIVE FIRE COLLISION
FALL DROWN ELECTRIC BARBED_WIRE FIRE_EXTINGUISHER SMOKE WATER_CANNON POISON
eFireType FIRE_TYPE_NONE FIRE_TYPE_MELEE FIRE_TYPE_BULLET FIRE_TYPE_PROJECTILE
FIRE_TYPE_VOLUMETRIC_PARTICLE eExplosionTag
EXP_TAG_DONTCARE EXP_TAG_GRENADE EXP_TAG_STICKYBOMB EXP_TAG_MOLOTOV
EXP_TAG_MOLOTOV_VOLATILE EXP_TAG_HI_OCTANE EXP_TAG_CAR EXP_TAG_PLANE
EXP_TAG_PETROL_PUMP EXP_TAG_DIR_STEAM EXP_TAG_DIR_FLAME EXP_TAG_DIR_WATER_HYDRANT
EXP_TAG_BOAT EXP_TAG_BULLET EXP_TAG_SMOKEGRENADE EXP_TAG_BZGAS EXP_TAG_GAS_CANISTER
EXP_TAG_EXTINGUISHER EXP_TAG_TRAIN EXP_TAG_DIR_FLAME_EXPLODE EXP_TAG_VEHICLE_BULLET
EXP_TAG_BIRD_CRAP EXP_TAG_FIREWORK EXP_TAG_TORPEDO EXP_TAG_TORPEDO_UNDERWATER
EXP_TAG_LANTERN EXP_TAG_DYNAMITE EXP_TAG_DYNAMITESTACK EXP_TAG_DYNAMITE_VOLATILE
EXP_TAG_AIR_TANK EXP_TAG_PLACED_DYNAMITE EXP_TAG_FIRE_ARROW EXP_TAG_DYNAMITE_ARROW
EXP_TAG_PHOSPHOROUS_BULLET EXP_TAG_LIGHTNING_STRIKE EXP_TAG_TRACKING_ARROW
EXP_TAG_MOTORBIKE EXP_TAG_DIR_GAS_CANISTER EXP_TAG_FLARE EXP_TAG_ROCKET EXP_TAG_TANKER
EXP_TAG_TANK_SHELL EXP_TAG_GAS_CANISTER_SMALL EXP_TAG_GAS_CANISTER_MEDIUM
EXP_TAG_GAS_CANISTER_LARGE EXP_TAG_PETROL_CAN EXP_TAG_TRUCK EXP_TAG_EXTINGUISHER_FOAM
EXP_TAG_EXTINGUISHER_POWDER EXP_TAG_EXTINGUISHER_WATER EXP_TAG_DIR_AIR EXP_TAG_FLASHBANG
EXP_TAG_PROXIMITY_MINE EXP_TAG_GAS_BARREL EXP_TAG_HELI EXP_TAG_CAR_ENGINE
EXP_TAG_BREACHING_CHARGE EXP_TAG_CAR_ELECTRIC EXP_TAG_DIR_WATER_HYDRANT_LOW
eWantedLevel WANTED_CLEAN WANTED_LEVEL1 WANTED_LEVEL2 WANTED_LEVEL3 WANTED_LEVEL4
WANTED_LEVEL5 WANTED_LEVEL6 DispatchType DT_Invalid DT_PoliceAutomobile
DT_PoliceHelicopter DT_FireDepartment DT_SwatAutomobile DT_AmbulanceDepartment
DT_PoliceRiders DT_PoliceRoadBlock DT_SwatHelicopter DT_PoliceBoat DT_OnFoot
DT_PoliceDogs DT_PolicePlane eEvasionState INACTIVE ACTIVE REPORTED WANTED ESCAPING
ESCAPED WantedLevelDisabled CWantedLevel CWantedResponse CWantedLevelThresholds
CDispatchService CDispatchResponse CDispatchData CLawDispatch CLawResponse CCrimeInfo
CCrimeInformation CrimeInformation CWitnessInformation CWitnessInfo CWitnessData
CIncidentData CIncidentInfo CLawData CPedModelInfo CVehicleModelInfo CPlayerInfo
m_lawFlags m_lawStateFlags m_wantedScore m_wantedLevel m_wantedDifficulty
m_wantedMiscFlags m_wantedSuppressCountA m_wantedSuppressCountB m_incidentType
m_incidentId m_incidentWantedScore m_incidentWantedLevel m_evasionState
m_wantedIncidentFlags m_dispatchFlags m_dispatchCopFlags m_bChaseEnabled
AmbientLawIgnorePed AllLawIgnorePed AllPoliceIgnorePed LawIgnorePed
PoliceIgnorePed EveryoneIgnorePed CannotBeArrestedByLaw SuppressLawReactions
SuppressLawDetection SuppressWitnessReports SuppressWitnesses AllPedsIgnorePedCrimes
bMissionDispatchEnabled bDispatchCops bForceMaxResponse LawSpawnDelay
WantedLevelThresholds ResponseDelay ReportCrime CrimeType WitnessType Reliability
WitnessRange HearingRange SightRange ReportDelay TimeToReport SearchRadius
InvestigateTime AlertRadius FleeDistance MaxWitnesses MinWitnesses NumWitnesses
fWitnessRange fHearingRange fSightRange fReportDelay fReliability fSearchRadius
fInvestigateTime fAlertRadius fFleeDistance fWitnessMemory fWitnessMemoryTime
bCanReport bMustReport bMustBeSeen bMustBeHeard bIgnoreLaw bReportsCrime
bRequiresLineOfSight LineOfSight RequiresLineOfSight VisualRange AudioRange
FieldOfView ConeOfVision VisionCone fFieldOfView fConeAngle NightPenalty
RainPenalty WeatherPenalty InteriorPenalty RecognitionRange MemoryTime ForgetTime
IdentificationRange DescriptionAccuracy ClothingDescription VehicleDescription
SuspectDescription LastKnownPosition LastKnownHeading CrimeScore WantedStars
MinWantedLevel MaxWantedLevel InstantReport DelayedReport AnonymousReport
eWitnessType eCrimeType eReportType eIncidentType WITNESS CRIME LAW DISPATCH
INCIDENT PED VEHICLE PLAYER NPC CIVILIAN COP POLICE GANG
eVehicleClass VehicleType VC_COMPACT VC_SEDAN VC_SUV VC_COUPE VC_MUSCLE
VC_SPORT_CLASSIC VC_SPORT VC_SUPER VC_MOTORCYCLE VC_OFF_ROAD VC_INDUSTRIAL
VC_UTILITY VC_VAN VC_CYCLE VC_BOAT VC_HELICOPTER VC_PLANE VC_SERVICE VC_EMERGENCY
VC_MILITARY VC_COMMERCIAL VC_RAIL VC_BUGGY VC_CART VC_PICKUP
VEHICLE_TYPE_NONE VEHICLE_TYPE_CAR VEHICLE_TYPE_PLANE VEHICLE_TYPE_QUADBIKE
VEHICLE_TYPE_DRAFT VEHICLE_TYPE_HELI VEHICLE_TYPE_BLIMP VEHICLE_TYPE_BIKE
VEHICLE_TYPE_BICYCLE VEHICLE_TYPE_BOAT VEHICLE_TYPE_CANOE VEHICLE_TYPE_TRAIN
CVehicle CPed CPedFactory CVehicleFactory CAutomobile CBike CBoat CHeli CPlane
CTrain CTrailer CSubmarine CDraftVehicle CQuadBike handlingName weaponName
weatherName scenarioName cameraName radioName shopName outfitName crimeName
witnessName dispatchName pedName vehicleName
EXTRASUNNY CLEAR CLOUDS SMOG FOGGY OVERCAST RAIN THUNDER CLEARING NEUTRAL SNOW
BLIZZARD SNOWLIGHT XMAS HALLOWEEN HAIL FOG SUN WIND MIST SANDSTORM HURRICANE
CWeather CWeatherManager CTimeCycle CTimeCycleModifier TimecycleModifier
CTimecycleModifier CClock timeCycleMod timeCycleModStrength
light_dir_col_r light_dir_col_g light_dir_col_b light_dir_mult
light_directional_amb_col_r light_directional_amb_col_g light_directional_amb_col_b
light_natural_amb_down_col_r light_natural_amb_up_col_r light_artificial_int_down_col_r
fog_start fog_near_col_r fog_density fog_falloff fog_base_height fog_horizon_tint
fog_cut_off fog_shadow_amount fog_shadow_falloff
sky_zenith_col_r sky_azimuth_col_r sky_zenith_transition_col_r
postfx_intensity postfx_correct_col_r postfx_shift_col_r postfx_vignetting_intensity
postfx_vignetting_radius postfx_motionblurlength postfx_exposure
reflection_lod_range_start reflection_lod_range_end far_clip
misc_bloom_intensity misc_hdr_intensity particle_light_intensity_mult
water_reflection water_reflection_far_clip water_reflection_lod
hh_min hh_max hh_start hh_end hh_speed hh_wetness hh_sun
DEFAULT_ANIMATED_CAMERA DEFAULT_SCRIPTED_CAMERA DEFAULT_SPLINE_CAMERA
DRUNK_SHAKE HAND_SHAKE CamPushInNeutral CCamera CCam CCamDirector
CinematicCamera GameplayCamera AimCamera FollowCamera FirstPersonCamera
fFov fNearClip fFarClip fMotionBlur fDofStrength CameraFov NearClip FarClip
CPopulation CPopZone CPopSchedule CPopCycle PedDensity VehicleDensity
ParkedDensity ScenarioPedDensity fPedDensity fVehicleDensity fParkedDensity
fScenarioPedDensity MaxPeds MaxVehicles MaxParked NumCopCars NumAmbientPeds
CScenario CScenarioPoint CScenarioChain CScenarioInfo CConditionalAnims
ScenarioType ScenarioPoint ChainOffset fRadius fTimeOfDay MinTime MaxTime
CWardrobe CPedOutfit COutfit COutfitManager OutfitPreset Component Drawable
Texture Palette Albedo Normal Material Skin Hair Beard Makeup Tattoo
CShop CShopData CShopItem CShopManager Price Cost Stat Unlock RequiredStat
BuyPrice SellPrice Stock Category ItemName DisplayName
CAudio CRadioStation RadioGenre RadioStation AudRadioStation ZoneRadio
FrontendRadio UserRadioTrack ExteriorRadio InteriorRadio
PLAYER COP MILITARY LAW COMPANION player_jason player_lucia jason lucia
DefaultGameMode SKEL_ROOT SKEL_Pelvis SKEL_Head SKEL_Spine0 CHASSIS BONNET
BUMPER_F BUMPER_R WHEEL_LF WHEEL_RF WHEEL_LR WHEEL_RR
CExtraContent SMandatoryPacksData CMapData CMapTypes CBaseArchetypeDef
CTimeArchetypeDef CMloArchetypeDef CMapZone CPopZoneData CCarGen CPickupData
CDoorTuning CExplosionTagData CFireData CConditionalSounds CAmbientModelSet
CAmbientModelSets CPedVariation CPedComponentSet CVehicleVariation
CVehicleKit CVehicleModColors CVehicleXenon CVehicleNeon
CurrencyPathset CURRENCY_CASH PATHSET_PLAYER_CURRENCY
CWeaponInventory carryClass active_longarm_limit active_shortarm_limit
active_class1_limit DamageType FireType
""".split()


def _configure_stdio() -> None:
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure is None:
            continue
        try:
            reconfigure(encoding="utf-8", errors="replace")
        except (OSError, ValueError):
            pass


def _joaat32(data: bytes) -> int:
    """Jenkins one-at-a-time over raw bytes. The final mix runs even for empty input."""
    h = 0
    for byte in data:
        h = (h + byte) & 0xFFFFFFFF
        h = (h + (h << 10)) & 0xFFFFFFFF
        h ^= h >> 6
    h = (h + (h << 3)) & 0xFFFFFFFF
    h ^= h >> 11
    h = (h + (h << 15)) & 0xFFFFFFFF
    return h


def joaat32_exact(text: str) -> int:
    """Case-sensitive JOAAT32 (atLiteralHashValue). ASCII bytes, no fold."""
    return _joaat32(text.encode("utf-8"))


def joaat32_lower(text: str) -> int:
    """Lowercase-folded JOAAT32 (atStringHash). Only ASCII A-Z is folded."""
    raw = text.encode("utf-8")
    folded = bytes(b + 32 if 65 <= b <= 90 else b for b in raw)
    return _joaat32(folded)


def ascii_lower(text: str) -> str:
    out = []
    for ch in text:
        o = ord(ch)
        if 65 <= o <= 90:
            out.append(chr(o + 32))
        else:
            out.append(ch)
    return "".join(out)


def parse_hash(text: str) -> int | None:
    match = HASH_RE.fullmatch(text.strip())
    if match is None:
        return None
    return int(match.group(1), 16)


def _has_letter(text: str) -> bool:
    return any(("A" <= ch <= "Z") or ("a" <= ch <= "z") for ch in text)


def _acceptable_path(text: str) -> bool:
    if not 4 <= len(text) <= 160 or not _has_letter(text):
        return False
    if "/" not in text and "\\" not in text:
        return False
    for ch in text:
        ok = (
            ("A" <= ch <= "Z")
            or ("a" <= ch <= "z")
            or ("0" <= ch <= "9")
            or ch in "_.:/\\-"
        )
        if not ok:
            return False
    return True


def _acceptable(token: str) -> bool:
    if not 3 <= len(token) <= 160 or not _has_letter(token):
        return False
    if IDENT_RE.fullmatch(token):
        return True
    if _acceptable_path(token):
        return True
    if QUALIFIED_RE.fullmatch(token):
        return True
    if FILENAME_RE.fullmatch(token):
        return True
    return False


def _good_stem(token: str) -> bool:
    if STEM_RE.fullmatch(token) is None:
        return False
    return any(ch in "aeiouAEIOU" for ch in token)


def harvest_text(text: str, *, qualified: bool) -> set[str]:
    found: set[str] = set(IDENT_RE.findall(text))
    if qualified:
        found.update(QUALIFIED_RE.findall(text))
    for run in PATH_RUN_RE.findall(text):
        if not _acceptable_path(run):
            continue
        found.add(run)
        last = re.split(r"[\\/]+", run)[-1]
        if FILENAME_RE.fullmatch(last):
            found.add(last)
            stem = last.rsplit(".", 1)[0]
            if IDENT_RE.fullmatch(stem):
                found.add(stem)
        elif IDENT_RE.fullmatch(last):
            found.add(last)
    return {token for token in found if _acceptable(token)}


def _section_table(data: bytes) -> list[tuple[str, int, int]]:
    if len(data) < 0x40 or data[:2] != b"MZ":
        raise ValueError("not a PE image (missing MZ)")
    e_lfanew = struct.unpack_from("<I", data, 0x3C)[0]
    if e_lfanew <= 0 or e_lfanew + 24 > len(data):
        raise ValueError("not a PE image (bad e_lfanew)")
    if data[e_lfanew:e_lfanew + 4] != b"PE\x00\x00":
        raise ValueError("not a PE image (missing PE signature)")
    coff = e_lfanew + 4
    _machine, nsections, _ts, _sym, _nsym, optsize, _chars = struct.unpack_from(
        "<HHIIIHH", data, coff
    )
    if nsections > 96 or optsize > 0x1000:
        raise ValueError("not a PE image (corrupt section header)")
    sec_off = coff + 20 + optsize
    end = sec_off + nsections * 40
    if end > len(data):
        raise ValueError("not a PE image (section table past end of file)")
    sections: list[tuple[str, int, int]] = []
    for index in range(nsections):
        off = sec_off + index * 40
        raw_name = data[off:off + 8].split(b"\x00", 1)[0]
        try:
            name = raw_name.decode("ascii")
        except UnicodeDecodeError:
            continue
        _vsize, _va, raw_size, raw_ptr = struct.unpack_from("<IIII", data, off + 8)
        sections.append((name, raw_ptr, raw_size))
    return sections


def read_named_sections(path: Path, names: tuple[str, ...]) -> bytes:
    data = path.read_bytes()
    chunks: list[bytes] = []
    wanted = set(names)
    for name, raw_ptr, raw_size in _section_table(data):
        if name not in wanted or raw_ptr == 0 or raw_size == 0:
            continue
        if raw_ptr > len(data):
            continue
        chunks.append(data[raw_ptr:raw_ptr + raw_size])
    return b"\n".join(chunks)


def discover_stems(tokens: set[str]) -> set[str]:
    stems: set[str] = set()
    for token in tokens:
        if _good_stem(token):
            stems.add(token)
            continue
        rest = None
        for prefix in STRIP_PREFIXES:
            if token.startswith(prefix) and len(token) > len(prefix):
                rest = token[len(prefix):]
                break
        if rest is None and len(token) > 4 and token[0] in "fnbueC" and token[1].isupper():
            rest = token[1:]
        if rest is not None and _good_stem(rest):
            stems.add(rest)
    return stems


def stem_variants(stems: set[str]) -> set[str]:
    out: set[str] = set()
    for stem in stems:
        if _acceptable(stem):
            out.add(stem)
        for prefix in VARIANT_PREFIXES:
            name = prefix + stem
            if _acceptable(name):
                out.add(name)
    return out


def _add_candidate(bucket: dict[str, str | list[str]], key: str, name: str) -> None:
    current = bucket.get(key)
    if current is None:
        bucket[key] = name
        return
    if isinstance(current, str):
        if current == name:
            return
        bucket[key] = sorted((current, name))
        return
    if name not in current:
        current.append(name)
        current.sort()


def compile_tables(tokens: set[str]) -> tuple[dict[str, str | list[str]], dict[str, str | list[str]], int]:
    final: set[str] = set()
    for token in tokens:
        if not _acceptable(token):
            continue
        final.add(token)
        folded = ascii_lower(token)
        if folded != token and _acceptable(folded):
            final.add(folded)
    if len(final) > MAX_TOKENS:
        raise ValueError(f"token cap exceeded ({len(final)} > {MAX_TOKENS})")
    lower: dict[str, str | list[str]] = {}
    exact: dict[str, str | list[str]] = {}
    for token in final:
        _add_candidate(exact, f"{joaat32_exact(token):08X}", token)
        _add_candidate(lower, f"{joaat32_lower(token):08X}", ascii_lower(token))
    return lower, exact, len(final)


def _collision_count(bucket: dict[str, str | list[str]]) -> int:
    return sum(1 for value in bucket.values() if isinstance(value, list))


def _take(dest: set[str], found: set[str]) -> int:
    fresh = {token for token in found if _acceptable(token) and token not in dest}
    if len(dest) + len(fresh) > MAX_TOKENS:
        raise ValueError("token cap exceeded while harvesting")
    dest.update(fresh)
    return len(fresh)


def _read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace")


def _glob_repo(repo: Path, pattern: str) -> list[Path]:
    if any(ch in pattern for ch in "*?["):
        return sorted(repo.glob(pattern))
    path = repo / pattern
    return [path] if path.is_file() else []


def harvest_sources(
    *,
    exe: Path | None,
    repo: Path | None,
    extra_dirs: list[Path],
) -> tuple[set[str], dict[str, int]]:
    tokens: set[str] = set()
    sources = {
        "rage_patterns": _take(tokens, set(RAGE_NAMES)),
        "repo_json": 0,
        "repo_text": 0,
        "extra": 0,
        "exe_identifiers": 0,
        "exe_path_stems": 0,
        "stem_variants": 0,
    }
    if repo is not None:
        if not repo.is_dir():
            raise ValueError(f"repo not found: {repo}")
        for pattern in REPO_JSON:
            paths = _glob_repo(repo, pattern)
            if not paths and "*" not in pattern:
                print(f"warning: missing {pattern}", file=sys.stderr)
            for path in paths:
                sources["repo_json"] += _take(tokens, harvest_text(_read_text(path), qualified=True))
        for rel in REPO_TEXT:
            path = repo / rel
            if not path.is_file():
                print(f"warning: missing {rel}", file=sys.stderr)
                continue
            sources["repo_text"] += _take(tokens, harvest_text(_read_text(path), qualified=True))
    for extra in extra_dirs:
        if not extra.is_dir():
            raise ValueError(f"extra dir not found: {extra}")
        for path in sorted(extra.glob("*.cs")):
            sources["extra"] += _take(tokens, harvest_text(_read_text(path), qualified=True))
    if exe is not None:
        if not exe.is_file():
            raise ValueError(f"exe not found: {exe}")
        blob = read_named_sections(exe, (".rdata", ".data"))
        text = blob.decode("latin-1")
        idents = {token for token in IDENT_RE.findall(text) if _acceptable(token)}
        paths = harvest_text(text, qualified=False)
        stems = {token for token in paths if token not in idents}
        sources["exe_identifiers"] += _take(tokens, idents)
        sources["exe_path_stems"] += _take(tokens, stems)
    sources["stem_variants"] = _take(tokens, stem_variants(discover_stems(tokens)))
    return tokens, sources


def build_payload(tokens: set[str], sources: dict[str, int]) -> dict[str, object]:
    lower, exact, count = compile_tables(tokens)
    return {
        "lower": lower,
        "exact": exact,
        "stats": {
            "tokens": count,
            "lower_entries": len(lower),
            "exact_entries": len(exact),
            "lower_collisions": _collision_count(lower),
            "exact_collisions": _collision_count(exact),
            "sources": sources,
        },
    }


def _atomic_write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    try:
        tmp.write_text(text, encoding="utf-8", newline="\n")
        tmp.replace(path)
    finally:
        if tmp.exists():
            tmp.unlink()


def save_dictionary(path: Path, payload: dict[str, object]) -> None:
    text = json.dumps(payload, ensure_ascii=True, separators=(",", ":"), sort_keys=True)
    _atomic_write(path, text + "\n")


def _as_candidates(value: object) -> str | list[str] | None:
    if isinstance(value, str):
        return value
    if isinstance(value, list) and all(isinstance(item, str) for item in value):
        return list(value)
    return None


def load_dictionary(path: Path) -> dict[str, object]:
    if not path.is_file():
        raise ValueError(f"dictionary not found: {path}")
    try:
        payload = json.loads(path.read_text(encoding="utf-8-sig"))
    except json.JSONDecodeError as exc:
        raise ValueError(f"dictionary is not JSON: {path}") from exc
    if not isinstance(payload, dict):
        raise ValueError("dictionary root must be an object")
    for key in ("lower", "exact", "stats"):
        if key not in payload:
            raise ValueError(f"dictionary missing {key}")
    for side in ("lower", "exact"):
        bucket = payload[side]
        if not isinstance(bucket, dict):
            raise ValueError(f"dictionary {side} must be an object")
        for name, value in bucket.items():
            if _as_candidates(value) is None:
                raise ValueError(f"dictionary {side}[{name}] is not a name or a list")
    if not isinstance(payload["stats"], dict):
        raise ValueError("dictionary stats must be an object")
    return payload


def lookup(bucket: object, hash_value: int) -> str | list[str] | None:
    if not isinstance(bucket, dict):
        return None
    return _as_candidates(bucket.get(f"{hash_value:08X}"))


def format_candidate(value: str | list[str] | None) -> str:
    if value is None:
        return "?"
    if isinstance(value, str):
        return value
    return "|".join(value)


def format_resolution(hash_value: int, payload: dict[str, object]) -> str:
    lower = lookup(payload.get("lower"), hash_value)
    exact = lookup(payload.get("exact"), hash_value)
    return (
        f"0x{hash_value:08X} lower={format_candidate(lower)} "
        f"exact={format_candidate(exact)}"
    )


def _is_hash_field(key: str) -> bool:
    if key.endswith("_resolved") or SKIP_KEY_RE.search(key):
        return False
    folded = key.lower()
    if folded in {"hash", "key", "name_hash", "vi_hash", "joaat", "joaat32"}:
        return True
    if folded.endswith("_hash") or folded.endswith("_joaat") or folded.endswith("_joaat32"):
        return True
    return "joaat" in folded


def _value_hash(value: object) -> int | None:
    if isinstance(value, str):
        return parse_hash(value)
    if isinstance(value, int) and not isinstance(value, bool) and 0 <= value <= 0xFFFFFFFF:
        return value
    return None


def _resolved_object(hash_value: int, payload: dict[str, object]) -> dict[str, object] | None:
    lower = lookup(payload.get("lower"), hash_value)
    exact = lookup(payload.get("exact"), hash_value)
    if lower is None and exact is None:
        return None
    return {"lower": lower, "exact": exact}


def annotate(node: object, payload: dict[str, object]) -> int:
    """Attach `<field>_resolved` beside cracked hash fields. Returns hit count."""
    hits = 0
    if isinstance(node, dict):
        rebuilt: dict[str, object] = {}
        for key, value in node.items():
            if key.endswith("_resolved"):
                continue
            hash_value = _value_hash(value) if _is_hash_field(key) else None
            if hash_value is None:
                hits += annotate(value, payload)
                rebuilt[key] = value
                continue
            rebuilt[key] = value
            resolved = _resolved_object(hash_value, payload)
            if resolved is not None:
                rebuilt[key + "_resolved"] = resolved
                hits += 1
        node.clear()
        node.update(rebuilt)
    elif isinstance(node, list):
        for item in node:
            hits += annotate(item, payload)
    return hits


def cmd_build(args: argparse.Namespace) -> int:
    extra = list(args.extra_dir or [])
    tokens, sources = harvest_sources(exe=args.exe, repo=args.repo, extra_dirs=extra)
    payload = build_payload(tokens, sources)
    out = Path(args.out)
    save_dictionary(out, payload)
    stats = payload["stats"]
    assert isinstance(stats, dict)
    print(f"wrote {out}")
    print(
        "tokens={tokens} lower_entries={lower_entries} exact_entries={exact_entries} "
        "lower_collisions={lower_collisions} exact_collisions={exact_collisions}".format(
            **{key: stats[key] for key in (
                "tokens",
                "lower_entries",
                "exact_entries",
                "lower_collisions",
                "exact_collisions",
            )}
        )
    )
    return 0


def _annotate_json(path: Path, payload: dict[str, object]) -> int:
    try:
        data = json.loads(path.read_text(encoding="utf-8-sig"))
    except json.JSONDecodeError as exc:
        raise ValueError(f"{path} is not JSON") from exc
    hits = annotate(data, payload)
    text = json.dumps(data, indent=2, ensure_ascii=True)
    if not text.endswith("\n"):
        text += "\n"
    _atomic_write(path, text)
    print(f"annotated {path} hits={hits}")
    return hits


def _resolve_text_file(path: Path, payload: dict[str, object]) -> int:
    for line_no, raw in enumerate(_read_text(path).splitlines(), start=1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        hash_value = parse_hash(line)
        if hash_value is None:
            raise ValueError(f"invalid hex {line!r} in {path}:{line_no}")
        print(format_resolution(hash_value, payload))
    return 0


def cmd_resolve(args: argparse.Namespace) -> int:
    payload = load_dictionary(Path(args.dict))
    pending: list[tuple[str, Path | int]] = []
    errors: list[str] = []
    for arg in args.hash_or_file:
        path = Path(arg)
        if path.exists():
            if path.is_file():
                pending.append(("file", path))
            else:
                errors.append(f"not a file: {arg}")
            continue
        hash_value = parse_hash(arg)
        if hash_value is None:
            errors.append(f"invalid hex: {arg}")
            continue
        pending.append(("hash", hash_value))
    if errors:
        for message in errors:
            print(message, file=sys.stderr)
        return 2
    for kind, item in pending:
        if kind == "hash":
            assert isinstance(item, int)
            print(format_resolution(item, payload))
            continue
        assert isinstance(item, Path)
        raw = item.read_text(encoding="utf-8-sig")
        stripped = raw.lstrip()
        if item.suffix.lower() == ".json" or stripped.startswith("{") or stripped.startswith("["):
            _annotate_json(item, payload)
        else:
            _resolve_text_file(item, payload)
    return 0


def _build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog="joaat_lookup")
    sub = parser.add_subparsers(dest="cmd", required=True)

    build = sub.add_parser("build", help="harvest names and write a JOAAT32 dictionary")
    build.add_argument("--out", required=True, help="dictionary JSON path (not committed)")
    build.add_argument("--exe", type=Path, help="PE image; .rdata and .data are scanned")
    build.add_argument("--repo", type=Path, help="VISE repo root for docs, natives, and headers")
    build.add_argument(
        "--extra-dir",
        action="append",
        type=Path,
        help="directory of extra *.cs sources (repeatable)",
    )

    resolve = sub.add_parser("resolve", help="resolve 0x hashes or annotate a JSON schema")
    resolve.add_argument("--dict", required=True, help="dictionary written by build")
    resolve.add_argument("hash_or_file", nargs="+", help="0x hash or a JSON schema path")
    return parser


def main(argv: list[str] | None = None) -> int:
    _configure_stdio()
    args = _build_parser().parse_args(argv)
    try:
        if args.cmd == "build":
            return cmd_build(args)
        if args.cmd == "resolve":
            return cmd_resolve(args)
    except (OSError, ValueError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    print("error: unknown command", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
