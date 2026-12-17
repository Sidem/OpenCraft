// Entry point: loads the wasm engine, opens the latest world or joins a co-op game (net/session.ts),
// builds the renderer, HUD, input, sound and panels, wires the pause menu (pause.ts), and runs the frame loop
// (input → `game.update` → co-op pump → sounds → streaming work → mesh events → render → name tags →
// HUD). Keeps no game state of its own; everything lives in the engine.

import './base.css';
import init from './wasm/engine.js';
import { SoundSystem } from './audio/sound';
import { GameRecorder } from './capture/recorder';
import { ComfortStore } from './comfort/settings';
import { ViewControls } from './controls/view';
import type { Coop } from './net/coop';
import { raiseFlare } from './flare';
import { hostWorld, startCoop } from './net/session';
import { tickWhenStalled } from './net/ticker';
import { Input } from './input';
import { PlanKeys } from './plan-keys';
import { wirePause } from './pause';
import { composeTextures } from './render/art-pack';
import { FrameTimes } from './render/frame-stats';
import { boxViews, waterConstants } from './render/frame';
import { drainMeshes } from './render/mesh-events';
import { DEFAULT_RADIUS, QualityStore } from './render/quality';
import { Renderer } from './render/renderer';
import { SignFaces } from './render/sign-faces';
import { wireTierPalette } from './render/tier-wire';
import { FIRST_SEED, message, openWorld, type Opened, Session } from './save/session';
import { WorldStore } from './save/store';
import { BlueprintLibrary } from './save/blueprint-store';
import { noStorage } from './ui/no-storage';
import { AnalyticsPanel } from './ui/analytics';
import { CodexPanel } from './ui/codex';
import { ComfortPanel } from './ui/comfort';
import { SkyStore } from './render/sky/settings';
import { weatherFrom } from './render/sky/weather';
import { SkyPanel } from './ui/sky';
import { isTouchDevice, showDesktopOnly } from './ui/desktop-only';
import { CoopPanel } from './ui/coop';
import { CraftQueueView } from './ui/craftqueue';
import { BlueprintPanel } from './ui/blueprints';
import { SitePanel } from './ui/site';
import { DronePanel } from './ui/drone';
import { LogbookPanel } from './ui/logbook';
import { CalendarPanel } from './ui/calendar';
import { BenchPanel } from './ui/bench-panel';
import { LedPanel } from './ui/led-panel';
import { LogicPanel } from './ui/sensor-panel';
import { SeismicPanel } from './ui/seismic';
import { GraderPanel } from './ui/grader';
import { QuarryPanel } from './ui/quarry';
import { SignPanel } from './ui/sign';
import { VaultPanel } from './ui/vault';
import { ConsolePanel } from './ui/console';
import { consoleHost } from './console/host';
import { Hints } from './ui/hints';
import { QuestHud } from './ui/quest-hud';
import { QuestJournal } from './ui/quest-journal';
import { wireHome } from './ui/home';
import { PlanCard } from './ui/plan-card';
import { ProspectPanel } from './ui/prospect';
import { Hud } from './ui/hud';
import { InventoryPanel } from './ui/inventory';
import { TodoList } from './ui/todo';
import { MachinePanel } from './ui/machine';
import { TrainPanel } from './ui/train';
import { Menu } from './ui/menu';
import { MapFilter } from './ui/map-filter';
import { MapInfo } from './ui/map-info';
import { Minimap } from './ui/minimap';
import { NameTags } from './ui/nametags';
import { Pins } from './ui/pins';
import { Scope } from './ui/scope';
import { PlayerList } from './ui/players';
import { ResearchPanel } from './ui/research';
import { SoundLab } from './ui/sound-lab';
import { Vignette } from './ui/vignette';
import { XrayBadge } from './ui/xray-badge';
import { HungerCue } from './ui/hunger-cue';
import { RestCue } from './ui/rest-cue';
import { WorldMap } from './ui/worldmap';
import { LeavePrompt } from './ui/leave-prompt';
import { PerfPanel } from './ui/perf-report';
import { QualityPanel } from './ui/quality';
import { SpeedrunStore } from './ui/speedrun-model';
import { SpeedrunOverlay } from './ui/speedrun-overlay';
import { SpeedrunPanel } from './ui/speedrun-panel';
import { VERSION } from './ui/patch-notes';
import { RecorderPanel } from './ui/recorder';
import { WorldsPanel } from './ui/worlds';
import { WorldUpgrade } from './ui/world-upgrade';

const MOUSE_SENSITIVITY = 0.0022; // radians per pixel at 100% (the comfort setting scales it)
// Streaming work (generating and meshing chunks) gets what a 60 fps frame has left after `game.update`: at most
// WORK_BUDGET_MS, at least WORK_MIN_MS. A step is not started when the slowest recent one would overrun it.
// Only the first load, before the world is ready once, may take LOADING_WORK_BUDGET_MS a frame.
const WORK_BUDGET_MS = 6;
const WORK_MIN_MS = 2.5;
const FRAME_ENGINE_MS = 13; // update + streaming work together
const LOADING_WORK_BUDGET_MS = 28;

const intParam = (params: URLSearchParams, name: string, fallback: number, min: number, max: number) => {
  const v = Number.parseInt(params.get(name) ?? '', 10);
  return Number.isFinite(v) ? Math.min(max, Math.max(min, v)) : fallback;
};

async function main(): Promise<void> {
  const menu = new Menu();
  const wasm = await init();
  const params = new URLSearchParams(location.search);
  const seed = params.has('seed') ? intParam(params, 'seed', FIRST_SEED, 0, 0xffffffff) : null;
  const quality = new QualityStore(params.has('rd') ? intParam(params, 'rd', DEFAULT_RADIUS, 2, 24) : null);
  const viewRadius = quality.settings.radius;
  // `?seed=` starts a new world once; dropping it makes a reload continue that world.
  if (seed !== null) {
    params.delete('seed');
    history.replaceState(null, '', params.size ? `?${params}` : location.pathname);
  }

  // ---- world: the latest one, kept saved (save/) and managed from the menu (ui/worlds.ts)
  const worlds = document.getElementById('worlds')!;
  // A development review world uses the real controls without reading or overwriting saved worlds.
  const preview = import.meta.env.DEV && params.has('preview');
  const store = preview ? null : await WorldStore.open().catch(() => null);
  let opened: Opened;
  let coop: Coop | null;
  try {
    ({ opened, coop } = await startCoop(params, viewRadius, () => openWorld(store, seed, viewRadius)));
  } catch (err) {
    // The latest world can't be loaded, or joining failed: offer the others instead of starting.
    menu.say(message(err));
    if (store) worlds.append(new WorldsPanel(store, null).el);
    menu.show('worlds');
    return;
  }
  const { game, meta } = opened;
  const library = await BlueprintLibrary.open(store, game);
  const session = store && !game.is_client() ? new Session(store, meta, game) : null;
  const upgrade = new WorldUpgrade({
    game,
    worldId: meta.id,
    save: async () => {
      session?.markChanged();
      await session?.save();
    },
  });
  if (store && session) document.getElementById('data-settings')!.append(new LeavePrompt(game, store, session).row);
  if (store) {
    const worldsPanel = new WorldsPanel(store, session, opened.notice, upgrade.card);
    upgrade.onStatus = (text) => worldsPanel.say(text);
    worlds.append(worldsPanel.el);
  } else worlds.append(preview ? 'Controls preview · this world is not saved' : noStorage(opened.notice));

  const canvas = document.getElementById('game') as HTMLCanvasElement;
  const instanceFloats = game.instance_floats();
  const renderer = new Renderer(canvas, viewRadius, instanceFloats, quality.settings.antialias, quality.settings.glow, quality.settings.linearLight);
  const engineTex = new Uint8Array(wasm.memory.buffer, game.texture_ptr(), game.texture_byte_len()).slice();
  // The hand-painted art pack (tools/art) over the engine's generated layers; `?art=off` shows the generated ones.
  const art = params.get('art') === 'off' ? null : await composeTextures(engineTex, game.texture_size(), game.texture_layers());
  const texPixels = art ? art.pixels : engineTex;
  const texSize = art ? art.size : game.texture_size();
  renderer.setTextures(texPixels, texSize, game.texture_layers(), art?.glow ?? null);
  renderer.setTurns(new Uint32Array(game.texture_turns()), new Uint16Array(game.texture_looks()));
  renderer.setColourPalette(new Float32Array(game.colour_palette()));
  renderer.setSeasonLayers(new Uint32Array(game.season_layers()));
  renderer.setWater(waterConstants(game));
  const hud = new Hud(game, texPixels, texSize);
  const tierPalette = wireTierPalette(game, renderer, hud, texPixels, texSize, document.getElementById('tier-palette')!);
  const comfort = new ComfortStore();
  const vignette = new Vignette(comfort);
  vignette.previewing = () => menu.previewing;
  const xray = new XrayBadge(game), rest = new RestCue(game), hunger = new HungerCue(game, (id) => hud.itemIcon(id));
  const comfortPanel = new ComfortPanel(comfort);
  document.getElementById('comfort')!.append(comfortPanel.screen);
  const skyStore = new SkyStore();
  skyStore.subscribe(() => (renderer.skySettings = skyStore.settings));
  document.getElementById('sky-settings')!.append(new SkyPanel(skyStore).el);
  const input = new Input(canvas);
  const views = new ViewControls(game, input, renderer, comfort);
  document.getElementById('menu-camera')!.append(comfortPanel.view);
  const sound = new SoundSystem();
  hud.setMuted(sound.silent);
  sound.subscribe(() => hud.setMuted(sound.silent));
  // Every block except air, with the sound material it uses.
  const blocks = Array.from({ length: game.block_count() - 1 }, (_, i) => ({
    id: game.block_item(i + 1),
    name: game.block_name(i + 1),
    material: game.block_sound(i + 1),
  }));
  const soundLab = new SoundLab(sound, blocks, (id) => hud.itemIcon(id));
  const todo = new TodoList(game, (id) => hud.itemIcon(id));
  const inventory = new InventoryPanel(game, (id) => hud.itemIcon(id), todo);
  inventory.onCraft = () => sound.ui();
  const machine = new MachinePanel(game, (id) => hud.itemIcon(id), inventory), trains = new TrainPanel(game, inventory);
  const research = new ResearchPanel(game, (id) => hud.itemIcon(id));
  research.onDone = () => sound.ui();
  const codex = new CodexPanel(game, (id) => hud.itemIcon(id), (kind) => sound.cue(kind));
  research.onCodex = () => (research.close(false), codex.open());
  research.onOpenRecipe = (item) => (research.close(false), inventory.openRecipe(item));
  const analytics = new AnalyticsPanel(game, (id) => hud.itemIcon(id));
  const hints = new Hints(game, renderer, () => sound.preview('powerup', 0));
  const questHud = new QuestHud(game, (id) => hud.itemIcon(id), meta.id);
  hints.isQuestActive = () => questHud.isActive;
  const questJournal = new QuestJournal(game, (id) => hud.itemIcon(id), questHud);
  questHud.onComplete = () => sound.cue('achieve');
  questHud.onOpenJournal = (id) => { questJournal.open(id); input.unlock(); };
  const blueprints = new BlueprintPanel(game, library, (id) => hud.itemIcon(id));
  const sites = new SitePanel(game), drone = new DronePanel(game, (id) => hud.itemIcon(id));
  const craftQueue = new CraftQueueView(game, (id) => hud.itemIcon(id));
  const prospect = new ProspectPanel(game);
  prospect.onReading = () => sound.cue('scan');
  const pins = new Pins(game, meta.pins);
  const logbook = new LogbookPanel(game, pins);
  const calendar = new CalendarPanel(game);
  const vault = new VaultPanel(game);
  const signEditor = new SignPanel(game);
  const ledPanel = new LedPanel(game);
  const logicPanel = new LogicPanel(game, (layer) => hud.tile(layer)), benchPanel = new BenchPanel(game);
  const seismic = new SeismicPanel(game, pins);
  seismic.onPulse = () => sound.cue('thump');
  const graderPanel = new GraderPanel(game, (id) => hud.itemIcon(id));
  graderPanel.onOpenSlots = (x, y, z) => machine.open(x, y, z);
  const quarryPanel = new QuarryPanel(game, (id) => hud.itemIcon(id), (x, y, z) => machine.open(x, y, z));
  const signFaces = new SignFaces(game, renderer, texSize);
  const adminConsole = new ConsolePanel(consoleHost(game, renderer, () => coop !== null));
  session?.keepPins(pins);
  const scope = new Scope(game, renderer, comfort, pins, () => input.locked, () => sound.ui());
  const mapFilter = new MapFilter();
  const mapInfo = new MapInfo();
  const minimap = new Minimap(game, wasm.memory, pins, mapFilter, mapInfo);
  const worldMap = new WorldMap(game, wasm.memory, pins, mapFilter, mapInfo);
  analytics.onShowOnMap = (block, at) => (analytics.close(false), worldMap.showMachines(block, at));
  const nameTags = new NameTags();
  const playerList = new PlayerList();
  const planCard = new PlanCard(game, (id) => hud.itemIcon(id));
  const plans = new PlanKeys(game, planCard, (text) => playerList.notice(text));
  const coopPanel = new CoopPanel(coop, {
    host: async () => beginCoop(await hostWorld(game, '')),
    leave: () => session?.finish() ?? Promise.resolve(),
  });
  document.getElementById('coop')!.append(coopPanel.el);
  // Screens the keys open (the action's kind names them); each frees the mouse while open.
  const screens = { blueprints, research, codex, analytics, drone, calendar, quests: questJournal, 'world-map': worldMap };
  const panels = [inventory, research, codex, questJournal, worldMap, blueprints, sites, analytics, logbook, calendar, vault, signEditor, ledPanel, logicPanel, benchPanel, seismic, graderPanel, quarryPanel, adminConsole, drone]; // a machine's panel is in the inventory
  const panelOpen = () => panels.some((p) => p.isOpen);

  // ---- menu / pointer lock (pause.ts)
  const closers = [research, codex, questJournal, blueprints, sites, worldMap, analytics, logbook, calendar, vault, signEditor, ledPanel, logicPanel, benchPanel, seismic, graderPanel, quarryPanel, adminConsole, drone];
  let recorder: GameRecorder | null = null;
  const pause = wirePause({ game, opened, viewRadius: () => quality.settings.radius, menu, canvas, input, sound, soundLab, session, inventory, closers, panelOpen, onMenuChange: (open) => recorder?.setMenuOpen(open) });
  wireHome(menu, game, sound, [
    { code: 'KeyE', name: 'Inventory and crafting', screen: inventory },
    { code: 'KeyP', name: 'Power and production', screen: analytics },
    { code: 'KeyT', name: 'Research', screen: research },
    { code: 'KeyM', name: 'World map', screen: worldMap },
  ], upgrade, () => questHud.trackedQuestId);

  // Handy for poking at the engine from the devtools console.
  let frameMs = 0, workMs = 0, stepMs = 0;
  const frames = new FrameTimes();
  const perf = new PerfPanel({ game, renderer, frames, sky: skyStore, quality, canvas, coop: () => coop, timing: () => ({ frameMs, workMs }) });
  document.getElementById('perf-settings')!.append(perf.el);
  document.getElementById('perf-banner')!.append(perf.banner);
  const qualityPanel = new QualityPanel({ store: quality, game, renderer, frames, notice: (text) => playerList.notice(text) });
  document.getElementById('quality-settings')!.append(qualityPanel.el);
  document.getElementById('quality-suggestion')!.append(qualityPanel.suggestion);
  const speedrun = new SpeedrunStore(meta.id);
  const speedrunOverlay = new SpeedrunOverlay(game, speedrun, (id) => hud.itemIcon(id));
  const speedrunPanel = new SpeedrunPanel(game, speedrun, (id) => hud.itemIcon(id));
  document.getElementById('speedrun-settings')!.append(speedrunPanel.el);
  recorder = new GameRecorder({
    canvas,
    sound,
    version: VERSION,
    frameMs: () => frameMs,
    hideMenu: () => {
      menu.el.classList.add('hidden');
      document.getElementById('resume-hint')?.classList.add('hidden');
      sound.unlock();
      if (!panelOpen()) void input.lock();
    },
    isMenuOpen: () => menu.isOpen,
  });
  const recorderPanel = new RecorderPanel(recorder);
  document.getElementById('record-settings')!.append(recorderPanel.el);
  input.onRecord = () => { void recorder?.toggle(); };

  const handles = {
    frames, perf, quality, qualityPanel, speedrun, speedrunOverlay, speedrunPanel, recorder, recorderPanel, game, menu, renderer, wasm, sound, soundLab, inventory, todo, machine, research, codex, analytics, blueprints, sites, drone, logbook, calendar, vault, signEditor, logicPanel, benchPanel, seismic, graderPanel, quarryPanel, adminConsole, hints, questHud, questJournal, prospect, minimap, worldMap, pins, session, coop, comfort, vignette, views, scope,
    iconCheck: async () => (await import('./ui/icon-check')).runIconCheck(game, (id) => hud.itemIcon(id), tierPalette),
  };
  Object.assign(window, { tekbloom: handles });

  // ---- frame loop
  let last = performance.now();
  let lastFrame = last;
  let lastSlot = game.selected_slot();
  let loaded = false; // the world has been ready once: from then on streaming never takes a loading-screen budget
  let wasReady = false;

  // Everything but drawing: input, the engine, co-op, panels, sounds, streaming work. A co-op tab whose
  // frames stopped (hidden, minimised) runs just this (net/ticker.ts), so a hidden host doesn't stop
  // everyone.
  const advance = (now: number) => {
    const dt = Math.min((now - last) / 1000, 0.1);
    last = now;

    // Also release the inspection view when a panel or window blur takes the pointer.
    views.advance((MOUSE_SENSITIVITY * comfort.settings.sensitivity) / 100 / game.scope_zoom());
    plans.advance(!input.held('F2') && input.held('KeyX'), !input.held('F2') && input.held('KeyZ'));
    for (const a of input.takeActions()) {
      if (views.action(a) || plans.action(a)) continue;
      if (a.kind === 'debug') hud.toggleDebug();
      else if (a.kind === 'hint') hints.skip();
      else if (a.kind === 'map') minimap.toggle();
      else if (a.kind === 'slot') {
        if (game.selected_slot() === a.slot) game.unselect_slot();
        else game.select_slot(a.slot);
      } else if (a.kind === 'unselect') game.unselect_slot();
      else if (a.kind === 'fly') game.toggle_fly();
      else if (a.kind === 'flare') raiseFlare(game, coop);
      else if (a.kind === 'drop') game.drop_selected();
      else if (a.kind === 'swap-hands') game.swap_offhand();
      else if (a.kind === 'pipette') playerList.notice(game.pipette());
      else if (a.kind === 'rotate') {
        if (!game.rotate_target()) {
          const why = game.rotate_refusal();
          if (why) playerList.notice(why);
        }
      }
      else if (a.kind === 'bend') game.bend_target();
      else if (a.kind === 'toggle-xray') playerList.notice(xray.toggle()); // "" once switched
      else if (a.kind === 'fetch') game.drone_fetch_held();
      else if (a.kind === 'take-item') game.take_target_item();
      else if (a.kind === 'scan-target') prospect.nextTarget();
      else if (a.kind === 'mute') sound.toggleMute();
      else if (a.kind === 'sound-lab') {
        // Open on the block being looked at, else on whatever was heard last (e.g. the ground).
        input.unlock();
        soundLab.open(game.has_target() ? game.block_sound(game.target_block()) : sound.lastMaterial);
      } else if (a.kind === 'console') {
        adminConsole.open(a.typed);
        input.unlock();
      } else if (a.kind === 'inventory') {
        inventory.open();
        input.unlock();
      } else if (a.kind in screens) {
        screens[a.kind as keyof typeof screens].open();
        input.unlock();
      }
    }
    // The widest view this frame can draw (a scope only narrows it): boxes outside it are not built (engine view_cone).
    game.set_view_cone(Math.max(renderer.fovY, (comfort.settings.fov * Math.PI) / 180), canvas.width / Math.max(1, canvas.height));
    const u0 = performance.now();
    game.update(dt);
    const updateMs = performance.now() - u0;
    coop?.pump();
    // A right-clicked machine with a panel: free the mouse and open it (a box opens like a chest).
    const request = game.take_panel_request();
    if (request.length === 3) {
      const [x, y, z] = request;
      if (!trains.open(x, y, z) && game.box_slots(x, y, z).length > 0) inventory.open([x, y, z]);
      else if (!trains.isOpen && !logbook.open(x, y, z) && !vault.open(x, y, z) && !signEditor.open(x, y, z) && !ledPanel.open(x, y, z) && !logicPanel.open(x, y, z) && !benchPanel.open(x, y, z) && !seismic.open(x, y, z) && !graderPanel.open(x, y, z) && !quarryPanel.open(x, y, z)) machine.open(x, y, z);
      input.unlock();
      sound.ui();
    }
    // A planner request: free the mouse and show the site panel.
    const site = game.take_site_request();
    if (site.length > 0) {
      sites.open(Array.from(site));
      input.unlock();
      sound.ui();
    }
    // Hotbar changes are engine actions that land on the next tick, so compare across frames.
    if (game.selected_slot() !== lastSlot) {
      lastSlot = game.selected_slot();
      sound.ui();
    }
    if (!document.hidden) {
      const events = new Float32Array(wasm.memory.buffer, game.sound_ptr(), game.sound_count() * 6);
      sound.playEvents(events, game.sound_count(), game.camera_yaw());
    }
    game.clear_sounds();
    const canopy = (seasonFoliage[43] + seasonFoliage[47] + seasonFoliage[55]) / 3;
    const dryCanopy = (seasonFoliage[63] + seasonFoliage[67]) / 2;
    sound.ambience.weather = { ...renderer.weather.ease.value, wind: wind[2], canopy, dryCanopy };
    if (!document.hidden) sound.poll(game, dt);

    loaded ||= game.ready();
    const budget = loaded ? Math.min(WORK_BUDGET_MS, Math.max(WORK_MIN_MS, FRAME_ENGINE_MS - updateMs)) : LOADING_WORK_BUDGET_MS;
    const w0 = performance.now();
    game.begin_work();
    for (let more = true, from = w0; more; ) {
      more = game.work_step();
      const now = performance.now();
      stepMs = Math.max(stepMs * 0.995, now - from); // the slowest recent step, slowly forgotten
      from = now;
      if (now - w0 + (loaded ? stepMs * 0.5 : 0) >= budget) break;
    }
    workMs = workMs * 0.9 + (performance.now() - w0) * 0.1;
    drainMeshes(game, wasm.memory, renderer);
    renderer.falling.take(game, performance.now());
    return dt;
  };

  // The engine's weather at the camera (render/sky/weather.ts), read four times a second; the renderer eases it.
  renderer.precip.roofSource = () => game.rain_roof(); // where rain stops (roofs, caves)
  renderer.grass.cellSource = () => game.grass_cells(); // nearby lit turf for lush 3D grass blades
  renderer.crops.cellSource = () => game.crop_cells(); // nearby planted farmland for instanced 3D crops
  renderer.animals.connect(() => game.visible_animals(), game.animal_floats(), game); // livestock and sea birds
  renderer.farTerrain.meshSource = (cx, cz, inner) => game.far_terrain_mesh(cx, cz, inner); // coarse distant horizon (GFX-FAR)
  renderer.voxelRt.occSource = (ox, oy, oz) => game.voxel_occupancy(ox, oy, oz); // experimental 3D occupancy volume (GFX-VOXEL)
  const readWeather = () => {
    const raw = game.weather_here();
    const rad = ((raw[10] ?? 270) * Math.PI) / 180;
    return { w: weatherFrom(raw), wind: [-Math.sin(rad), Math.cos(rad), raw[9] ?? 0] as [number, number, number] };
  };
  let { w: weather, wind } = readWeather(), weatherRead = -1e9, cloudFieldTick = -1;
  const weatherNow = (now: number) => {
    if (now - weatherRead > 250) {
      weatherRead = now;
      ({ w: weather, wind } = readWeather());
      const ft = game.cloud_field_tick();
      if (ft !== cloudFieldTick) {
        cloudFieldTick = ft;
        renderer.setCloudField(game.cloud_field(), game.cloud_field_period());
      }
    }
    return weather;
  };

  // Seasonal foliage and ground uniforms, re-read only when the year fraction moves noticeably (or after a time jump).
  let seasonYear = -1, seasonFoliage = new Float32Array(game.season_foliage()), seasonGround = new Float32Array(game.season_ground());
  const seasonNow = () => {
    const yf = game.year_fraction();
    if (Math.abs(yf - seasonYear) > 1e-4) {
      seasonYear = yf;
      seasonFoliage = new Float32Array(game.season_foliage());
      seasonGround = new Float32Array(game.season_ground());
    }
  };

  const frame = (now: number) => {
    const t0 = performance.now();
    lastFrame = t0;
    frames.tick(now, menu.isOpen);
    const dt = advance(now);
    const ready = game.ready();
    seasonNow();

    if (!wasReady) {
      const loaded = game.chunks_loaded(), pending = game.chunks_pending();
      menu.loading(ready ? 100 : Math.min(99, Math.round((loaded / Math.max(1, loaded + pending)) * 100)));
      wasReady = ready;
    }

    views.frame();
    scope.update();
    const hasTarget = game.has_target();
    signFaces.update();
    const eye: [number, number, number] = [game.eye_x(), game.eye_y(), game.eye_z()];
    // Poll grass cells before taking zero-copy views into wasm.memory.buffer, since `grass_cells()` can grow wasm memory.
    renderer.pollGrass(eye, now);
    renderer.render({
      eye,
      yaw: game.camera_yaw(),
      pitch: game.camera_pitch(),
      target: hasTarget ? [game.target_x(), game.target_y(), game.target_z()] : null,
      targetFit: !hasTarget ? [] : Array.from(game.target_fit()),
      targetCorners: !hasTarget ? [] : Array.from(game.target_corners()),
      selectedItem: Array.from(game.selected_item_box()),
      mineProgress: game.mine_progress(),
      time: game.sun_time(),
      days: game.day_number() - 1 + game.time_of_day(),
      weather: weatherNow(now),
      wind,
      seasonFoliage, seasonGround,
      lineCells: game.line_cells(),
      quarryBoxes: quarryPanel.quarryBox() ?? game.placement_box(),
      cracks: game.quarry_cracks(),
      chopMark: game.chop_mark_at(),
      underwater: game.eye_in_water(),
      satellites: game.sky_satellites(),
      // Zero-copy views into `wasm.memory.buffer` come last so no earlier wasm allocation in this frame can detach them.
      ...boxViews(game, wasm.memory, instanceFloats),
      held: new Float32Array(wasm.memory.buffer, game.held_light_ptr(), game.held_light_count() * 4),
      halos: new Float32Array(wasm.memory.buffer, game.halo_ptr(), game.halo_count() * game.halo_floats()),
      haloCount: game.halo_count(),
      haloFloats: game.halo_floats(),
      fire: new Float32Array(wasm.memory.buffer, game.fire_ptr(), game.fire_count() * game.fire_floats()),
      fireCount: game.fire_count(),
      fireFloats: game.fire_floats(),
      smoke: new Uint32Array(wasm.memory.buffer, game.smoke_ptr(), game.smoke_count() * game.smoke_floats()),
      smokeCount: game.smoke_count(),
      smokeFloats: game.smoke_floats(),
      smokePhase: game.smoke_phase(),
      renderTime: game.render_time(),
    });
    recorder?.onGameFrame(now);
    vignette.update(dt, game.camera_yaw(), game.camera_pitch(), game.eye_x(), game.eye_y(), game.eye_z());
    xray.update();
    rest.update();
    hunger.update();
    const labels = new Float32Array(wasm.memory.buffer, game.label_ptr(), game.label_count() * 4);
    nameTags.update(labels, game.label_count(), renderer, (id) => coop?.name(id));

    frameMs = frameMs * 0.9 + (performance.now() - t0) * 0.1;
    qualityPanel.update(now, frameMs, ready && !menu.isOpen && !panelOpen() && !document.hidden);
    hud.update(now, { frames, frameMs, workMs, ...renderer.stats });
    speedrunOverlay.update();
    if (menu.previewing && Math.floor(now / 500) !== Math.floor((now - dt * 1000) / 500)) {
      speedrunPanel.refresh();
      recorderPanel.refresh();
    }
    inventory.update(); // and the machine panel shown in it
    logicPanel.update();
    benchPanel.update();
    graderPanel.update();
    quarryPanel.update();
    research.update(now);
    codex.update();
    analytics.update(now);
    hints.update();
    questHud.update();
    questJournal.update();
    void library.sync();
    todo.update();
    planCard.update(now);
    craftQueue.update();
    prospect.update();
    minimap.update(now);
    worldMap.update(now);
    playerList.update(coop, input.held('Tab'), now);
    coopPanel.update(now);
    requestAnimationFrame(frame);
  };

  // A co-op session, from the URL or the menu: notices, chat (the console's line), its end (back to the menu, the world stopped),
  // and ticking on while this tab gets no frames (net/ticker.ts), so a hidden host doesn't stop everyone.
  function beginCoop(c: Coop): Coop {
    coop = handles.coop = c;
    c.onNotice = (text) => playerList.notice(text);
    c.onChat = (from, text) => adminConsole.hear(from, text);
    adminConsole.say = (text) => c.say(text);
    c.onEnd = (reason) => {
      adminConsole.say = null;
      menu.play.disabled = true;
      input.unlock();
      pause();
      menu.show('together');
      coopPanel.end(reason);
    };
    tickWhenStalled(() => lastFrame, () => advance(performance.now()));
    return c;
  }

  requestAnimationFrame(frame);
  if (coop) beginCoop(coop);
}

if (isTouchDevice()) {
  showDesktopOnly();
} else {
  main().catch((err: unknown) => {
    console.error(err);
    const text = document.getElementById('loading-text');
    if (text) text.textContent = `Failed to start: ${err instanceof Error ? err.message : String(err)}`;
  });
}
