import { invoke } from "@tauri-apps/api/core";
import { openPath } from "@tauri-apps/plugin-opener";
import type { WidgetKind } from "./widgets";

export interface DockApp {
  id: string;
  name: string;
  /** .lnk path, handed to the shell to launch it and to get its icon. */
  target: string;
  /** Lower-case path of the program it starts (to match running windows). */
  exe: string | null;
}

export interface AppWindow {
  hwnd: number;
  title: string;
  minimized: boolean;
}

export interface RunningApp {
  /** Grouping key: lower-case program path, or "aumid:<id>" for Store apps. */
  exe: string;
  name: string;
  /** What to ask the shell for the icon (program path, or shell:AppsFolder\<AUMID> for Store apps). */
  icon: string;
  /** Top-most first. */
  windows: AppWindow[];
}

export interface Running {
  apps: RunningApp[];
  foreground: number;
}

export interface SystemStatus {
  /** null on machines without a battery. */
  battery: { percent: number; charging: boolean; plugged: boolean; remainingMin: number | null; saver: boolean } | null;
  /** null when there is no audio output. */
  volume: { level: number; muted: boolean } | null;
  network: {
    kind: "wifi" | "ethernet" | "none";
    name: string | null;
    signal: number | null;
    /** Wi-Fi is associating / authenticating / looking for a network. */
    connecting: boolean;
    /** Ethernet link speed. */
    linkMbps: number | null;
  };
  /** null when there is no Bluetooth radio. */
  bluetooth: boolean | null;
  /** A connected Bluetooth device (audio first), with how many are connected. */
  btDevice: { name: string; kind: BtDevice["kind"]; count: number } | null;
}

export interface WifiNetwork {
  ssid: string;
  signal: number;
  secured: boolean;
  connected: boolean;
  /** Saved profile: connects without a password. */
  known: boolean;
  /** "enterprise" networks need Settings (user + password). */
  security: "open" | "personal" | "enterprise" | "other";
  /** Saved networks: connects by itself when in range. */
  auto: boolean | null;
}

export interface BtDevice {
  name: string;
  connected: boolean;
  kind: "audio" | "input" | "phone" | "computer" | "other";
  /** Hex address, to forget it. */
  address: string;
  /** An audio device Helios can connect / disconnect. */
  audio: boolean;
  /** Battery it reports while connected. */
  battery: number | null;
}

/** A nearby device that isn't paired yet. */
export interface BtFound {
  id: string;
  name: string;
  kind: BtDevice["kind"];
}

export interface AudioOutput {
  id: string;
  /** "Altavoces", "Auriculares"… */
  name: string;
  /** "Realtek(R) Audio", "AirPods de Ana"… */
  device: string;
  default: boolean;
  bluetooth: boolean;
}

export type PowerMode = "efficiency" | "balanced" | "performance";
export type PowerAction = "sleep" | "lock" | "signout" | "restart" | "shutdown";

/** A connected Bluetooth device that reports its battery level. */
export interface DeviceBattery {
  name: string;
  percent: number;
  kind: "audio" | "mouse" | "keyboard" | "input" | "phone" | "other";
}

export type FlyoutKind = "wifi" | "bluetooth" | "sound" | "battery" | "widgets" | "calendar" | "power" | "tray" | "layouts";

/** One of the six widget arrangements, with where each enabled widget lands (grid cells). */
export interface LayoutPreview {
  id: string;
  name: string;
  /** [kind, column, row, columns wide, rows tall]. */
  items: [WidgetKind, number, number, number, number][];
}

export interface WidgetLayouts {
  cols: number;
  rows: number;
  /** The arrangement the widgets are in right now (null: moved by hand). */
  active: string | null;
  layouts: LayoutPreview[];
}

/** A notification area icon (Steam, OneDrive, antivirus…). */
export interface TrayIcon {
  id: string;
  /** Tooltip. */
  tip: string;
  /** PNG data URL. */
  icon: string;
}

/** The centred panel window: the full task list, or the pomodoro. */
export type PanelKind = "tasks" | "pomodoro" | "weather";

export const api = {
  /** Open the centred panel (`arg`: the task to show). */
  openPanel: (kind: PanelKind, arg?: string) => invoke<void>("open_panel", { kind, arg: arg ?? null }),
  panelShown: () => invoke<{ kind: PanelKind; arg: string | null } | null>("panel_shown"),
  closePanel: () => invoke<void>("close_panel"),
  /** A Windows notification. */
  notify: (title: string, body: string) => invoke<void>("notify", { title, body }),
  /** Open the quick settings card under the icon centred at `x` (CSS px); same kind again closes it. */
  openFlyout: (kind: FlyoutKind, x: number) => invoke<boolean>("open_flyout", { kind, x }),
  flyoutSize: (height: number) => invoke<void>("flyout_size", { height }),
  closeFlyout: () => invoke<void>("close_flyout"),
  flyoutKind: () => invoke<FlyoutKind | null>("flyout_kind"),
  wifiNetworks: () => invoke<WifiNetwork[]>("wifi_networks"),
  /** Rejects with "NEEDS_PASSWORD" for networks without a saved profile. */
  wifiConnect: (ssid: string) => invoke<void>("wifi_connect", { ssid }),
  wifiDisconnect: () => invoke<void>("wifi_disconnect"),
  /** Join a network without a saved profile (password for secured ones); resolves once connected. */
  wifiJoin: (ssid: string, password: string | null, hidden = false) => invoke<void>("wifi_join", { ssid, password, hidden }),
  wifiForget: (ssid: string) => invoke<void>("wifi_forget", { ssid }),
  wifiSetAuto: (ssid: string, on: boolean) => invoke<void>("wifi_set_auto", { ssid, on }),
  /** Nearby unpaired Bluetooth devices (takes ~6 s). */
  btScan: () => invoke<BtFound[]>("bt_scan"),
  btPair: (id: string) => invoke<void>("bt_pair", { id }),
  btForget: (address: string) => invoke<void>("bt_forget", { address }),
  /** Connect / disconnect a Bluetooth audio device (BtDevice.audio). */
  btAudioConnect: (name: string, connect: boolean) => invoke<void>("bt_audio_connect", { name, connect }),
  audioOutputs: () => invoke<AudioOutput[]>("audio_outputs"),
  setAudioOutput: (id: string) => invoke<void>("set_audio_output", { id }),
  powerAction: (action: PowerAction) => invoke<void>("power_action", { action }),
  powerMode: () => invoke<PowerMode | null>("power_mode"),
  setPowerMode: (mode: PowerMode) => invoke<void>("set_power_mode", { mode }),
  batteryHealth: () => invoke<{ percent: number; fullMwh: number; designMwh: number } | null>("battery_health"),
  radios: () => invoke<{ wifi: boolean | null; bluetooth: boolean | null }>("radios"),
  setRadio: (kind: "wifi" | "bluetooth", on: boolean) => invoke<void>("set_radio", { kind, on }),
  bluetoothDevices: () => invoke<BtDevice[]>("bluetooth_devices"),
  audioDevice: () => invoke<string | null>("audio_device"),
  /** Battery, sound, network and Bluetooth, for the top bar. */
  systemStatus: () => invoke<SystemStatus>("system_status"),
  /** Connected Bluetooth devices that report their battery level (for the battery widget). */
  deviceBatteries: () => invoke<DeviceBattery[]>("device_batteries"),
  /** Widget window: catch the mouse over the card (true) or let every click through to the desktop. */
  widgetInteractive: (on: boolean) => invoke<void>("widget_interactive", { on }),
  /** Widget edit mode, on mouse down: move the calling widget with the mouse; its place is remembered. */
  widgetDrag: () => invoke<void>("widget_drag"),
  /** Enabled desktop widgets, in gallery order. */
  widgetsConfig: () => invoke<WidgetKind[]>("widgets_config"),
  /** Turn a widget on/off; resolves to the enabled list (every window also hears "widgets-changed"). */
  setWidgetEnabled: (kind: WidgetKind, on: boolean) => invoke<WidgetKind[]>("set_widget_enabled", { kind, on }),
  /** Edit mode for all the widgets at once (every window hears "widgets-editing"). */
  widgetsEditing: () => invoke<boolean>("widgets_editing"),
  setWidgetsEditing: (on: boolean) => invoke<void>("set_widgets_editing", { on }),
  /** Put every widget back in the tidy default arrangement (forgets where they were moved). */
  arrangeWidgets: () => invoke<void>("arrange_widgets"),
  /** The six arrangements of the enabled widgets on this screen (for the chooser). */
  widgetLayouts: () => invoke<WidgetLayouts | null>("widget_layouts"),
  /** Arrange every widget with one of the six arrangements; they glide into place. */
  setWidgetLayout: (layout: string) => invoke<void>("set_widget_layout", { layout }),
  /** The clock widget's style (src/lib/clock.ts); every window hears "clock-style" when it changes. */
  clockStyle: () => invoke<string>("clock_style"),
  /** Change the clock's style; it may change size (1×1 / 2×1) and move to a free spot. */
  setClockStyle: (style: string) => invoke<void>("set_clock_style", { style }),
  /** Screen brightness 0–100; null when the screen doesn't allow it (desktop monitors). */
  brightness: () => invoke<number | null>("brightness"),
  setBrightness: (level: number) => invoke<void>("set_brightness", { level }),
  /** Bytes received / sent since boot over the physical network adapters (two readings → speed). */
  netCounters: () => invoke<{ rx: number; tx: number }>("net_counters"),
  /** Output volume 0–100 and/or mute. */
  setVolume: (v: { level?: number; muted?: boolean }) => invoke<void>("set_volume", { level: v.level ?? null, muted: v.muted ?? null }),
  /** This top bar / dock / widget page has painted (the startup screen waits for all of them). */
  shellReady: () => invoke<void>("shell_ready"),
  /** The desktop wallpaper, small, as a data URL (startup screen, shown blurred); null when there is none. */
  splashWallpaper: () => invoke<string | null>("splash_wallpaper"),
  /** The notification area icons ("hidden icons"), collected by Helios. */
  trayIcons: () => invoke<TrayIcon[]>("tray_icons"),
  /** Click a notification area icon like Windows does (closes the card first). */
  trayClick: (id: string, button: "left" | "right" | "double") => invoke<void>("tray_click", { id, button }),
  /** Apps pinned to the Windows taskbar. */
  pinnedApps: () => invoke<DockApp[]>("pinned_apps"),
  /** Open anything the shell understands (.lnk, .exe, folder, ms-settings:, shell:…). */
  launch: (target: string) => invoke<void>("launch", { target }),
  /** Open app windows grouped by program, the way the taskbar sees them. */
  runningApps: () => invoke<Running>("running_apps"),
  focusWindow: (hwnd: number) => invoke<void>("focus_window", { hwnd }),
  /** Dock window: the rect (CSS px x, y, w, h) of the open windows list, so it catches the mouse; null when closed. */
  dockMenuHit: (rect: [number, number, number, number] | null) => invoke<void>("set_dock_menu_hit", { rect }),
  minimizeWindow: (hwnd: number) => invoke<void>("minimize_window", { hwnd }),
  /** The shell's own icon as a data: URL (path, .lnk or parsing name like "::{CLSID}"). */
  shellIcon: (target: string, size = 128, thumb = false) => invoke<string>("shell_icon", { target, size, thumb }),

  open: (path: string) => openPath(path),
  quit: () => invoke<void>("quit"),
  /** Switch between the full desktop mode and a normal window; resolves to the new mode (true = desktop). */
  toggleDesktopMode: () => invoke<boolean>("toggle_desktop_mode"),
  /** true while Helios is the desktop (taskbar hidden, dock in its own window). */
  desktopMode: () => invoke<boolean>("desktop_mode"),

};
