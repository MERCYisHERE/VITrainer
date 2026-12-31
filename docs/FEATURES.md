# VITrainer feature catalog

[Back to VITrainer](../README.md) · [Changelog](../Changelog.txt)

This catalog follows the v1.0.0 menu, which carries forward the v2.4.44 gameplay implementation. The available entries and variants depend on the current character, the vehicle's actual equipment and model, the loaded game assets, and the runner's verified native interfaces. Searchable catalogs are data-driven, so their full item lists are best browsed in-game.

## 1. Player

### Health, movement and abilities

- Heal; Clean (blood, mud and visible damage); Keep Clean; Get Unstuck; Invincible.
- Infinite Ammo, Infinite Stamina, Infinite Dead Eye/Focus and No Fall Damage.
- Fast Run: running and sprinting are twice as fast, with the game's own collisions; walking stays normal.
- No Ragdoll: cars, falls, shoves, trips, hits, explosions and scripts never make you fall over (only dying does).
- Always Wet and All Oiled Up, using the skin composition and character/outfit-change handling.
- Fly is a camera-relative player/vehicle movement mode with its own On/Off, Fly Speed and Transparency controls. It suppresses collision while active and protects the landing when returning to normal movement.
- Abilities includes Super Jump, Invisible, Ignored by Everyone, Seatbelt, Health Regeneration, adjustable height on supported character models, damage received, Launch Player Up, Trip, and character flags (including restrictions on critical hits and entering the driver's seat).
- Wanted controls display the current level and maximum wanted level, clear or choose a level, and keep Never Wanted active when enabled.
- Relationship Status and Criminal Status can be set to the available story values.
- Money contains wallet/cash adjustments, set or add custom amounts, bank account selection, balance and withdrawal. Native game wallet limits and valid story accounts determine what amounts are accepted.
- Inventory Items uses the game's inventory interfaces for available item categories.

### Character & Clothes

**Model Changer**

- Restore Original Character; full searchable model list; persistent story characters; appearance catalog categories; animals; people seen during the session; play as the nearest person; detailed nearby person inspector.
- Character Swap integrates with the model changer. The selected appearance goes onto the compatible protagonist, with Jason and Lucia keeping their own story identity, money, weapons, phone and mission context. Each lead can maintain an independent look. The game's own wardrobe and barber can continue to dress the lead.
- Saved Characters is under Character Swap. Save your current look or copy the nearest person's look, then play as that saved character or spawn a dressed copy nearby. Rename, overwrite and delete saved records. Preset outfits for supported models can be selected when applicable.
- Model-dependent clothing, animation and story-state limitations are handled by the game. Restore Original Character returns to Jason or Lucia's original appearance when applicable.
- Nearby inspection can identify worn assets, view models and details, teleport near a person and resume ambient activity.

**Character Customization**

- Jason and Lucia each keep their own look: what you put on one never changes the other, and it stays on when you switch characters, leave or enter a house, load a game or start it again. Only the menu, the game's wardrobe and shops, and the loadout wheel change it, and only on the character you play.
- Your whole look stays: taking off a hat, glasses, mask, parachute or armor in the game changes only that piece, for Jason, Lucia and swapped characters. In the shower the clothes come off; Exit and Dress puts back what you wore, Exit leaves you undressed. A style picked with the loadout wheel's Change Style stays on. On the wheel's ITEMS tab, Take Off takes a hat, mask, glasses, headphones or vest off at once, and Put On gives the same piece back in the same style.
- Independent Hats, Masks & Vests (Character Swap page): on, putting on or taking off a hat, glasses, mask, vest or bag only changes the character you are playing. Off, the other lead takes their own off and puts it back on when you do, as in the game. Default off.
- Worn Now shows currently equipped items. Saved Outfits supports saving, applying, overwriting, renaming and deleting outfits.
- Search All Items, All Clothes and Model Default Clothes provide access to the model-specific and broader searchable catalogs. Items with related names are organized into garment families. Texture and style levels are browsable where available.
- Clothes categories include T-shirts and tops, shirts, sweatshirts, hoodies, jackets and coats, vests, bras and swimwear, dresses, jumpsuits, coveralls, pants, shorts, skirts, leggings, shoes, socks, hats, helmets, masks, glasses, headphones, necklaces, watches, bracelets, rings, gloves, bags, armor, outfits and uniforms.
- Jewelry & Accessories includes compatible accessories, including grillz. Facial preview behavior is provided when supported.
- Hair & Beard includes hairstyles, hair color, facial hair, facial hair/brow color and brows; Makeup & Nails includes available face, makeup and cosmetic settings. Body & Face includes model-compatible body shape, face, skin, body hair and other appearance options.
- Physique is below Body & Face. It exposes Strength, Stamina, Melee Stamina, Grit, Muscle, Body Fat, five build presets, six-region Fine Tune, Reset Physique, Restore Ranks and Advanced Body Shape. Attribute controls use compatible story-character and Body Shapes bindings.
- Tattoos lists equipped/unequipped status. Select a tattoo to apply it and select again to remove it, with category and removal controls available.
- Ready-Made Outfits previews the available looks. Appearance Details displays the active model and worn asset metadata.
- Preview: highlighting a garment or compatible color/style requests a temporary outfit change. Confirm Wear to commit. Changing the highlight or backing out restores the prior look. Remove unequips an item or category as supported. Undo Last Change and Redo Last Change restore the relevant committed appearance states. Invalid or unconfirmed native selections produce feedback rather than silently substituting another model.
- Character Camera can automatically frame the selected garments, face, tattoos and accessories; the player can rotate to inspect the look. Change orbit distance, height, angle and motion in the camera settings.

**Jiggle Physics**

- Separate player and NPC profiles under Player > Character & Clothes > Jiggle Physics.
- Breast and butt settings provide Amount, Stiffness, Damping, presets and Preview Motion. Animation-driven pose sampling allows supported motion to respond while the character is in an animation.
- NPC mode applies the selected profile to the 15 nearest eligible female rigs within 20 feet (6.096 m) of the player. Bounded radius, rig tracking and per-frame sampling reduce cost. Check Player Rig and Check NPC Rigs display discovery status.

**Animations & Stances**

- Categorized scenario/clip browser, Search All Animations, Play On target selection, Scenario Method, Intro Animation, replay last animation, random animation, upper-body-only and hold-last-pose controls.
- Stop Animation cancels the active selection. Available standing, sitting, leaning, lying, dancing, drinking, smoking, phone/camera, exercise, chores, protagonist, buddy, kneeling, cowering, props, vehicles, swimming, animal, gesture, social, horror and additional scenario categories.
- Hands Up, Cower, Crouch, Low Stealth, Alert Stance, Prone and nearby ambient activity controls (bench, wall, ATM) where the built-in game function supports the player.

## 2. Vehicle

### Spawner and vehicle library

- All Vehicles, Search All Vehicles and 26 vehicle classes. The classes cover Super, Sports, Muscle, Sports Classics, Coupes, Sedans, Compacts, SUVs, Pickups, Commercial/Trucks, Trailers, Off-road, Vans, Motorcycles, Emergency, Military, Helicopters, Planes, Boats, Industrial, Utility, Service, Bicycles, Carts, Trains and Other.
- Named factory models and available game variants, including emergency, police, mission and unique builds. Variants are grouped under the matching vehicle and spawned using the corresponding asset identity.
- Showroom card uses the vehicle's local game preview texture, including matching variant art when present. Vehicles without an available image do not require a blank preview window.
- Spawn Options controls placement, seating, cleanup and spawning limit (1–50), delete previous vehicle, and showroom settings. Search and model variants are sorted for quick navigation.
- Saved Vehicles records the vehicle's appearance and supported customization state from the current vehicle. Choose a saved build, spawn, rename, overwrite or delete it. Vehicle-specific data is restored through the available factory/part interfaces. Saved builds display associated preview images when found.

### Customization

The current customization layout is organized into Pro Builds, Cosmetics, Bodywork, Performance, Wheels and Interior. The categories and names use the game shop's part records, learned labels and recipes, with model-specific availability. Stance and Engine Swap appear within the appropriate customization groups.

- Pro Builds: compatible named bodykits, factory/curated builds and liveries. Preview the build before committing it.
- Cosmetics: Respray, curated liveries, paint effects, glass/window options, emissive effects, trim and Underglow. Respray uses named shop colors and finishes, including metallic, matte and flip finishes. Colors may be multi-piece recipes combining primary, secondary and pearlescent paint. Stock restores the previous factory paint.
- Underglow: shop-compatible front, side and rear underglow choices; Disco Ride cycles RGB illumination alongside installed neon.
- Bodywork: available front/rear bumpers, hoods, fenders, side skirts, grilles, splitters, spoilers, roofs, exhaust/body panels, mirrors, accessories and other shop-supported styles and variants.
- Performance: engine/powertrain, transmission, induction, braking, exhaust, handling and compatible shop upgrades for the current vehicle. Select specific parts instead of having to buy an entire preset.
- Wheels: rims, tires, named six-channel rim colors, material/finish and compatible sizing/offset options.
- Interior: upholstery, seats, trim, cabin colors, steering wheel and available interior styles. Categories are generated from the current vehicle's mod kit; the game decides valid combinations.
- Stance sliders: front/rear camber, track width, front/rear spacers, wheel spacing, rim offset, rim size, wheel radius, wheel width, ride height and factory suspension where corresponding parts exist. Values are displayed in degrees, millimeters or other applicable physical units.
- License Plate editing and randomization when the vehicle supports the plate interface; Restore Condition and Restore Factory Parts.
- Preview and history: the highlighted option is temporarily applied. Confirm to retain it; back restores the committed build. Maintain an undo/redo history of committed part changes and saved appearance state. Customization camera framing exposes live changes.

**Engine Swap**

- Choose donor Engine Sound, Engine Torque and Horsepower independently or restore each factory value. Donor entries are organized by the actual vehicle categories and engine data, with supported torque, power and RPM limits displayed when known.
- Selection uses the game's supported audio override request, and a scoped torque evaluation override for the selected vehicle engine. Horsepower scaling adjusts the rev range. Chassis, wheels and the recipient's drivetrain are retained.
- Induction contains Naturally Aspirated (remove compatible shop boost), Turbo Upgrade, Supercharger Upgrade, Coal Roll exhaust effect and Induction Volume. Turbo Sound sets the spool and the blow-off together, Supercharger Sound sets the whine; each changes only its own sound, never the rest of the vehicle, and is saved with the vehicle. Only the fitted upgrade is heard: with the turbo on, a factory supercharger is silent, and the other way round.
- Restore Factory Engine restores the factory audio, torque, power and rev ranges. Saved vehicle records preserve compatible engine selection; game-owned vehicle registration and donor engine cylinder information are limited to the identities/records the implementation exposes. Unknown cylinder layouts remain unclassified.

### Vehicle tools

- Repair & Clean, Flip Upright, Invincible Vehicle, No Cosmetic Damage (visible damage protection and scrape decal clearing), Keep Vehicle Clean, More Power, Infinite Boost, Boost, Remove Tracker, Clone Key.
- Delete Current Vehicle/vehicle deletion; removal waits for the appropriate exit/ownership path. Freeze or hide the vehicle; auto-flip, auto-repair, bulletproof tires, drift tires, tire-grip control, infinite fuel and refuel.
- Fly Mode, steal the nearest car, launch/explode the aimed-at vehicle, Burnout, Handbrake, interior light, engine health, add nitrous, instant stop and horn boost.
- Doors: open all, shut all, open or shut individual doors/hood/trunk, break off doors, lock control where available.
- Lights & Dirt: headlight state, high beams, emergency lights/siren, turn signals, hazards, mute siren, Dirt level, Dirt Color, Rainbow Dirt. Selecting a dirt level lets the selected dirt show instead of automatically cleaning it off.
- Autopilot: drive to waypoint, cruise around, stop, adjust autopilot speed. Stunts: hop, reverse slam, launch up, barrel kick, instant stop and related controls.
- Vehicle Utilities: remember a vehicle, bring it back, deliver it to waypoint, mark/remove its map marker, clear stolen state, extinguish vehicle fire. Native ownership and model availability affect these operations.

## 3. Weapons

- Browse all available weapons by Pistols, SMGs, Rifles, Shotguns, Snipers, Launchers, Heavy, Throwables and Melee categories, with search, live equipped state and matching local game picture cards when available.
- Attachments displays weapons that the player carries. Browse compatible attachment/appearance slots and select supported parts; remove or change parts using the current game's attachment records.
- Saved Weapon Loadouts: Build a Loadout, choose weapon slots by category, preview images for the selected entries, save, apply, rename or remove drafts. Applying a draft uses the game's inventory transactions and reports refused items. Equipped/inventory restrictions can limit a request.
- Give All Weapons, Remove All Weapons, Refill Ammo, Fill All Owned Ammo Types, Remove All Ammo, No Reload, damage multiplier, Long Guns You Can Carry and One-Hit Kills.
- Enable Impact Effects with adjacent live controls for the Impact Effect, Explosion Type, Explosion Size and Explosion Sound. The effect runs when the game confirms a shot. Available choices cover explosive/fire and other supported impact or utility effects.
- Explosive Melee; Gravity Gun with hold distance and launch force, pick up/throw compatible vehicles, people and props; Start a Fire Where I Am and Put Out Fires Nearby.
- Ammu-Nation Snapshot records the in-game attachment editor for diagnostics and matching asset data.

## 4. Teleport

- Teleport to Waypoint, auto-teleport to waypoint, undo last teleport, nearest road where available.
- Curated Places categories, Community Locations browser, My Saved Spots, Save This Spot, rename, overwrite, delete, reorder, Go There and Set As Waypoint.
- Teleport to coordinates; show current coordinates; enter the nearest vehicle; enter last vehicle. The target must exist/load on the current game build.

## 5. World

- Weather presets and world atmosphere controls. Rain and snow use available game weather overrides; Wind Controls let you adjust native wind speed and direction, including Calm and factory restore.
- A weather picked under World > Weather stays until you pick another one or Natural. It wins over the "Weather Fix" of the translation layers, which used to bring the natural weather back every couple of minutes. Natural hands the weather back to the game and that fix.
- Water Menu (below Weather) contains Sea Level with Normal, Drain (-50 m), Ankle Flood (+3 m), Street Flood (+8 m), Rooftop Flood (+25 m) and Atlantis (+60 m). The native physical ocean offset, rendered water surface, ocean grid extent and culling bounds are updated. Normal restores the original water state.
- Waves contains Game's, Calm, Light, Choppy, Storm and Hurricane presets, using the native three-layer ocean swell parameters.
- Time & Physics: current time, D-pad Left/Right to move by an hour, choose exact time or preset, Freeze Time directly below time, day-cycle speed, game speed/bullet time, gravity (zero-G through super-heavy), traffic density, rain, snow, wind and integrated Pause Game/Resume, Hide HUD/Minimap, next radio track. World settings are session-oriented; use normal/default values to restore them.
- NPCs: clothing controls for confirmed adult NPCs, all eligible people or female-only, with appearance restoration when disabled; population density and nearby management.
- Clear Area: configurable radius and types, Clear Now, Keep Area Clear, clear ambient traffic and pedestrians.
- City Controls: date and original-date restoration, pedestrian density, boarding the nearest train, auto-skip cutscenes and other available city actions.
- Chaos: explode/launch/freeze/unfreeze/remove nearby cars, remove nearby objects, orbital strike, ground slam, fireworks, meteor shower, force field and Black Hole where exposed.

## 6. Peds & Bodyguards

- Spawn searchable people or animals with a chosen role. Spawn Bodyguard, Spawn Attacker and ordinary spawns use separate behavior. Attackers intentionally oppose the player; companions are managed through bodyguard controls.
- Squad Weapon categorized by weapon type with images when available. Bodyguards Are Invincible, dismiss bodyguards, dismiss attackers, clone the player as bodyguard, attack, follow, hold here, arm bodyguards, disarm nearest/everyone nearby.
- NPC inspection and appearance actions use the compatible game/model interfaces; existing game scenarios and model streaming behavior can affect NPC commands.

## 7. Camera

- Drift Mode follows vehicle movement and slides. Three camera position styles: free/follows path, locked with slide swing, and locked to the rear. Live settings for Swing Amount, Max Swing Angle, Swing Feel, Max Swing Speed, Distance, Height, Look Ahead, Tilt, FOV, Widen With Speed, Widen In Slides, Pull Back With Speed, pull/push speeds, Swing Above and Blend In and Out.
- Customization Camera automatically frames vehicle or character edits, with independent character and vehicle orbit and preview motion settings.
- Adaptive First Person: On/Off, Look Range, Look Amount, Turn Speed, Return Speed, Response, Start Angle, Minimum Speed, Spin Cut-Off and Hand Back Delay; Reset To Defaults.
- Realistic Steering Wheel supports a wider visible lock-to-lock steering wheel range, distinct from the actual steering physics. Supported hand animation alignment is included.
- Camera View, field of view and available first-person/hood/bumper views. Native First Person provides additional first-person settings under Mods.
- Free Camera: camera-relative movement with separate look, free camera speed, field of view and roll. Optional 0.1x slow-world mode, Teleport Me Here, Ghost Observer. Dolly path keyframes, play, loop, duration and stop/clear.
- Effects: available native camera-motion presets (including intoxication and other shake/motion styles) with no required screen filter. Effect Settings has intensity, playback speed, duration limit and Always On; Stop Effect cancels it.

## 8. Graphics

- Screen Filters: selectable filters, night vision and thermal vision, filter strength, exposure, saturation and contrast. Filters Off removes the adjustments.
- Detail Distance includes lower performance-oriented and higher detail choices, subject to the game's rendering limits.
- Default Filters toggles Bright Sun/Overhead Glare Vignette, High-Speed/Fast Driving Vignette and Nitrous Blue Tint separately. The nitrous camera pull-back remains available when the blue tint is disabled.

## 9. Mods

The Mods page hosts native and scripted companion features. Integrated settings use the active plugin's configuration and runtime API. Where a plugin supports safe live reload, changes can take effect without restarting; the interface reports unsupported or refused operations.

- Classic Mode: Free Combat (it steps aside by itself while a wardrobe or shop menu is up, so LB and RB turn the pages), Steal Any Car, essential character/mission ally permissions, Free Karma and relationship/karma restoration.
- Body Studio and Wardrobe: compatible face, hair and body choices; presets, independent body/appearance regions, sculpt controls, skin details, body shape and fit, muscle/fat, body oil/sweat, cosmetic detail, NPC body distribution, outfit combinations and held-target controls. Mature-content controls are limited to eligible adult models.
- Undress Wheel and Mandy & Vicky Wardrobe Tab with their own switches, supported character/body integrations and configuration.
- Chainsaw Weapon: auto-grant, wheel placement, effects, rumble and sound volume controls.
- Unlocked Photomode: compatible photomode access and settings.
- VI Emotes: configured emote wheel, animation catalog, player/NPC synchronization, playback and audio/volume settings and wheel bindings.
- Lucia Emotes: independent native wheel, custom poses, expression/mood controls, pose-related physics, cancel-on-move, stop and reload custom poses, keyboard/controller binding settings.
- VISF (VI Sex Framework): optional adult-oriented companion module, enabled and configured through its own submenu, with eligible adult characters only.
- Car Trunk Wardrobe: accessible wardrobe interaction at supported vehicles, configured wardrobe settings and activation through its own integrated plugin.
- Native First Person: native camera plugin on/off, configured FOV and input controls. Default enabled in the packaged settings. With a renderer that has a first-person view of its own (the native renderers of TEQUILA and XIAOHU), that one switches the view and this adds the camera menu prompt and the field of view.
- Discord RPC: optional Rich Presence with enable/disable and configurable information display; connection status is surfaced through the integrated settings. Requires a running compatible Discord client.
- Manual Transmission: automatic/manual mode, editable keyboard/gamepad mapping, gear indicator and drivetrain/shift settings. Packaged gamepad default is **B upshift, X downshift, LB clutch** (Circle, Square and L1 on a PlayStation pad). Xbox and PlayStation controllers work on classic and native renderers. The gear decides the direction: Right Trigger drives (backwards in R), Left Trigger is only ever the brake. Below 1st is R once nearly stopped; standing still, one downshift from any gear is 1st. With the clutch held a shift is instant, without it slower (not with the Level 3 transmission upgrade); a clutch let go at low revs bogs the engine down. Native First Person and Manual Transmission share the loader's lifecycle interfaces.
- Volumetric Tire Smoke: rolling tire smoke that follows RPM and wheel speed, on hard surfaces only, with drift trails that hang in the air. Turn it on or off and change every setting while you play; off restores the game's own tire smoke.
- Legal Open Carry: hold a gun or wear it on your back, shoulder or hip and nobody minds; patrols no longer stop to have it put away. Aiming, shooting and killing still get the game's own reaction, and so does the gun while you are wanted. Turn it on or off while you play.
- Radio Volume: turn the car radio up or down from the game's own radio menu. Hold the radio button (D-Pad Left, or Q) and press Y / B, or Up / Down; a slider under the song and artist shows the volume and comes and goes with the menu. Three styles, an on/off switch, and the volume is saved. Manual Transmission leaves the buttons alone while the radio menu is up.
- Mods phone folder: detects registered mod apps and foreign native home tiles, including compatible BBC apps such as Fappages and Pester. Launch events are preserved. Four tiles per row, vertically expanding to three rows (12 per page), with additional pages for more apps. Native apps are moved after the folder is present.

## 10. Menu Settings

- Sixteen themes and custom colors for header, text, highlight, panel and opacity; menu sounds and controls.
- Menu size and width, scalable text and header; Header Logo Size; header backgrounds (10 artworks), matching logo colors, Header Background Blur. Page headers share the branding.
- Position presets Top Left, Top Right, Bottom Left, Bottom Right and Custom manual horizontal/vertical placement.
- Menu Profiles save and restore preferences, with edits applied to the active profile. Reset Menu Settings; Resume Last Menu; Clean Recording Mode (F4 exits).
- Animations > Background includes Snowfall, Reactive Triangles, Signal Lines, Drifting Embers, Orbit Grid, Rain on Glass, Circuit Routes, Aurora Ribbons, Constellation Map and Selection Ripples, plus Off. Controls include speed, origin, color, density and opacity. Aurora Ribbon Height is 1–3 menu rows.
- Animations > Logo includes Breathe, Soft Float, Focus Pulse, Slow Tilt, Light Sweep, Prism Sweep, Underline Trace, Perspective Rock, Satin Glint and Soft Lock-In, plus Off. Speed, Intensity and Sweep Color.
- Animations > Transition includes Classic Slide & Fade, Fade, Soft Scale, Vertical Drift, Wipe Reveal, Right Glide, Center Shutter, Lens Pull, Hinge Drop and Diagonal Reveal, plus Off. Open/Close Duration and Travel & Scale.
- Debug: Basic, Debug and Trace logging, frame timing capture, log location, Record Vehicle Snapshot, Find Vehicle Part Names. These tools record native/action information, loading state, timing and shop catalogs for diagnosing problems. Diagnostic captures are opt-in; stop the recorder when finished.
- Run Inside the Game's Scripts allows the native script dispatcher to run trainer actions through a compatible story-script context when available.

## 11. Progression

- Missions: Skip Cutscene, Skip Mission, Skip Checkpoint On Fail, Check For Active Cutscenes, Fail Active Mission, Freeze Mission Timers, Also Freeze Other Script Timers and Mission Timer Status. Timer freeze resumes held countdowns from their previous point when disabled and can also hold scheduled script events.
- Player Progression > Unlock All applies supported persistent cosmetic and attachment awards through the game's story award system. Unlock Map stores the reveal preference and reapplies it to the game's pause map/minimap in future VITrainer sessions.

## 12. Quick Access

- Search, Favorites, Recent actions, Live Player Monitor and Script Hook Status. Add or revisit favorite actions and inspect health, wanted level, coordinates, speed, game time and FPS.
- Menu profile management and available story/player utility actions. Searchable asset lists also expose their own local search controls.

## 13. More Features and extensibility

- Prop Browser searchable game objects, place/spawn and entity controls for creating scenes.
- HUD Readout and Entity Overlay show supported game state, speed/peak speed, location, entity and telemetry information. Use Clean Recording Mode to hide VITrainer overlays during capture.
- Scripts & Mods: Luau Scripts (enable/disable, reload individual or all, create starter script, install examples), Plugin Menus (custom menus provided by plugins/scripts), Plugins (list native ASIs, enable/disable and reload where the plugin supports lifecycle operations), script/Discord connection and hook status.
- Built-in VISE 1.2.2 runtime, profile validation, package support, native and Luau interfaces, layered XML/PSIN two-layer VFS, image/texture resources, native-mode runner support, and compatible ViceHook 0.34.0/Scripthook interfaces. See [Script Extender](SCRIPT-EXTENDER.md).

## Notes on feature availability

VITrainer exposes game-build-specific functions. Some vehicles lack a matching mod kit or showroom image. Some outfits, animations and NPC models need additional compatible game assets. The engine catalog distinguishes known data from unidentified engine types. Graphics functionality listed here is the shipped filter, distance and camera system; separate driver-specific neural rendering, HDR and upscaler capabilities remain dependent on their own backends. The current code does not establish universal compatibility for every third-party mod or every future game build.
