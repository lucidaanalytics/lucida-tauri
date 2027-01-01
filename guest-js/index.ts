// `@lucida-analytics/tauri`: the page's side of tauri-plugin-lucida. Every call is forwarded to the native client;
// the webview itself never sends anything. Uses the IPC entry `@tauri-apps/api` wraps, so there is no dependency.

export type Props = Record<string, unknown>;
export type FlagValue = boolean | string;

interface TauriWindow {
  __TAURI_INTERNALS__?: { invoke(cmd: string, args?: Props): Promise<unknown> };
}

async function call<T = void>(command: string, args?: Props): Promise<T> {
  const ipc = (globalThis as TauriWindow).__TAURI_INTERNALS__;
  if (!ipc) throw new Error("[lucida] not running inside Tauri");
  return (await ipc.invoke(`plugin:lucida|${command}`, args)) as T;
}

export const capture = (event: string, properties?: Props): Promise<void> => call("capture", { event, properties });
export const screen = (name: string, properties?: Props): Promise<void> => call("screen", { name, properties });
export const identify = (accountId: string, set?: Props, setOnce?: Props): Promise<void> => call("identify", { accountId, set, setOnce });
export const reset = (): Promise<void> => call("reset");
export const group = (groupType: string, key: string, properties?: Props): Promise<void> => call("group", { groupType, key, properties });
export const optIn = (): Promise<void> => call("opt_in");
export const optOut = (): Promise<void> => call("opt_out");
export const isOptedOut = (): Promise<boolean> => call("is_opted_out");
export const distinctId = (): Promise<string> => call("distinct_id");
export const getFeatureFlag = async (key: string): Promise<FlagValue | undefined> =>
  (await call<FlagValue | null>("feature_flag", { key })) ?? undefined;
export const getFeatureFlagPayload = (key: string): Promise<unknown> => call("feature_flag_payload", { key });
export const getAllFlags = (): Promise<Record<string, FlagValue>> => call("all_flags");
export const reloadFlags = (): Promise<void> => call("reload_flags");
export const flush = (): Promise<void> => call("flush");
export const trayMenuAction = (id: string): Promise<void> => call("tray_menu_action", { id });
export const deepLinkOpened = (url: string): Promise<void> => call("deep_link_opened", { url });
export const notificationClicked = (id: string): Promise<void> => call("notification_clicked", { id });
export const updateChecked = (from: string, to?: string): Promise<void> => call("update_checked", { from, to });
export const updateInstalled = (from: string, to: string): Promise<void> => call("update_installed", { from, to });
