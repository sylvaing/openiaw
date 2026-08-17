// Catalogue ECU chargé une fois depuis le backend.

import { writable } from "svelte/store";
import { api, type EcuCatalogEntry } from "./api";

export const catalog = writable<EcuCatalogEntry[]>([]);

let loaded = false;

export async function loadCatalog(): Promise<void> {
  if (loaded) return;
  catalog.set(await api.getEcuCatalog());
  loaded = true;
}
