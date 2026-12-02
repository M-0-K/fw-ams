/**
 * UI language: German (original) and English.
 *
 * Texts stay where they are used, as a pair: `tr("Übersicht", "Overview")`. Same convention as
 * the backend (`fw_ams_i18n::tr`), so a text can never miss its translation. The language comes
 * from the backend (setting "system" is resolved there, same as for notifications and the tray).
 *
 * `useLang()` in the root component of each window subscribes to changes; everything below
 * re-renders and reads the new language through `tr()`, `locale()` and `num()`.
 */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import type { Lang } from "./bindings/Lang";

export type { Lang };

const CACHE_KEY = "fw-ams-lang";

function cached(): Lang {
  try {
    const v = localStorage.getItem(CACHE_KEY);
    if (v === "de" || v === "en") return v;
  } catch {
    // no storage (tests, private mode)
  }
  return navigator.language?.toLowerCase().startsWith("de") ? "de" : "en";
}

let current: Lang = cached();

export const lang = (): Lang => current;

/** BCP 47 tag for numbers, dates and times */
export const locale = (): string => (current === "de" ? "de-DE" : "en-US");

/** The German or the English text (or any other value) for the current language */
export function tr<T>(de: T, en: T): T {
  return current === "en" ? en : de;
}

function apply(l: Lang) {
  current = l;
  document.documentElement.lang = l;
  try {
    localStorage.setItem(CACHE_KEY, l);
  } catch {
    // ignore
  }
}

/**
 * Current language, kept live: asks the backend at start and after every settings change.
 * Call it in the root component of a window.
 */
export function useLang(): Lang {
  const [l, setL] = useState<Lang>(current);

  useEffect(() => {
    let active = true;
    const refresh = () =>
      invoke<Lang>("get_language")
        .then((v) => {
          if (!active) return;
          apply(v);
          setL(v);
        })
        .catch(() => {});
    refresh();
    const unlisten = listen("settings", refresh);
    return () => {
      active = false;
      unlisten.then((f) => f());
    };
  }, []);

  return l;
}

/**
 * Object whose properties are looked up in the current language on every access, for lookup
 * tables used outside components (`chargeStateLabel[state]`)
 */
export function localized<T extends object>(build: () => T): T {
  const target = (Array.isArray(build()) ? [] : {}) as T;
  return new Proxy(target, {
    get: (_, key) => {
      const value = build();
      const v = Reflect.get(value, key);
      return typeof v === "function" ? v.bind(value) : v;
    },
    has: (_, key) => key in build(),
    ownKeys: () => Reflect.ownKeys(build()),
    getOwnPropertyDescriptor: (_, key) => {
      const d = Reflect.getOwnPropertyDescriptor(build(), key);
      return d && { ...d, configurable: true };
    },
  });
}
