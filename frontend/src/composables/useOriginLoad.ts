import { computed, ref } from "vue";
import {
  chooseCatalogDirectory,
  getCatalogDirectory,
  describeIpcError,
  getCurrentOrigin,
  listCatalogDatasets,
  loadOrigin,
} from "../origin-bridge";
import type { CatalogDatasetEntry, OriginDatasetDto } from "../origin-types";

export type LoadStatus = "idle" | "loading" | "loaded" | "failed";

/**
 * Owns Catalog discovery and the published Origin load state.
 * Cross-domain handoff to Test Dataset remains in App.vue.
 */
export function useOriginLoad() {
  const datasets = ref<CatalogDatasetEntry[]>([]);
  const selectedId = ref("");
  const loading = ref(false);
  const loadStatus = ref<LoadStatus>("idle");
  const loadError = ref("");
  const discoveryError = ref("");
  const origin = ref<OriginDatasetDto | null>(null);
  const refreshing = ref(false);
  const catalogDirectory = ref("");
  const choosingCatalog = ref(false);
  let directoryGeneration = 0;
  let refreshDatasetsPromise: Promise<void> | null = null;
  let refreshDatasetsRequested = false;
  let originGeneration = 0;

  const selectedDataset = computed(
    () => datasets.value.find((dataset) => dataset.id === selectedId.value) ?? null,
  );

  function refreshDatasets(): Promise<void> {
    if (refreshDatasetsPromise) {
      // A refresh requested during an active read must not be dropped.
      refreshDatasetsRequested = true;
      return refreshDatasetsPromise;
    }

    refreshing.value = true;
    refreshDatasetsPromise = (async () => {
      try {
        do {
          refreshDatasetsRequested = false;
          discoveryError.value = "";
          try {
            datasets.value = await listCatalogDatasets();
            if (!datasets.value.some((dataset) => dataset.id === selectedId.value)) {
              selectedId.value = datasets.value.find((dataset) => dataset.available)?.id ?? "";
            }
          } catch (error) {
            // Keep the last successful Catalog projection on discovery failure.
            discoveryError.value = describeIpcError(error);
          }
        } while (refreshDatasetsRequested);
      } finally {
        refreshing.value = false;
      }
    })().finally(() => {
      refreshDatasetsPromise = null;
    });

    return refreshDatasetsPromise;
  }

  async function refreshCatalogDirectory(): Promise<void> {
    const generation = ++directoryGeneration;
    try {
      const directory = await getCatalogDirectory();
      if (generation === directoryGeneration) catalogDirectory.value = directory;
    } catch {
      // Directory display is auxiliary; the discovery result carries errors.
    }
  }

  async function selectCatalogDirectory(onChanged: () => Promise<void>): Promise<void> {
    if (choosingCatalog.value || refreshing.value || loading.value) return;
    choosingCatalog.value = true;
    try {
      const selection = await chooseCatalogDirectory();
      if (!selection) return;
      directoryGeneration += 1;
      catalogDirectory.value = selection.directory;
      datasets.value = selection.datasets;
      discoveryError.value = "";
      if (selection.changed || !datasets.value.some((entry) => entry.id === selectedId.value)) {
        selectedId.value = datasets.value.find((entry) => entry.available)?.id ?? "";
      }
      if (selection.changed) {
        originGeneration += 1;
        origin.value = null;
        loadStatus.value = "idle";
        loadError.value = "";
        await onChanged();
      }
    } finally {
      choosingCatalog.value = false;
    }
  }

  async function refreshCurrentOrigin(): Promise<void> {
    const generation = ++originGeneration;
    try {
      const current = await getCurrentOrigin();
      if (generation === originGeneration) origin.value = current;
    } catch (error) {
      // Stale refreshes must not overwrite state owned by a newer Load attempt.
      if (generation === originGeneration) {
        loadError.value = describeIpcError(error);
      }
    }
  }

  async function startLoad(
    onLoaded?: (loadedOrigin: OriginDatasetDto) => Promise<void>,
  ): Promise<void> {
    const selected = selectedDataset.value;
    if (loading.value || !selected || !selected.available) return;

    // Invalidate startup refreshes before the Load operation takes ownership.
    originGeneration += 1;
    // Keep the busy guard active through the page's post-load handoff.
    loading.value = true;
    loadStatus.value = "loading";
    loadError.value = "";
    try {
      let loadedOrigin: OriginDatasetDto;
      try {
        loadedOrigin = await loadOrigin(selected.id);
      } catch (error) {
        // Keep the previous Origin in place; only this attempt changes to Failed.
        loadStatus.value = "failed";
        loadError.value = describeIpcError(error);
        return;
      }

      // A refresh started while Load was in flight must not replace this Origin.
      originGeneration += 1;
      origin.value = loadedOrigin;
      loadStatus.value = "loaded";
      await onLoaded?.(loadedOrigin);
    } finally {
      loading.value = false;
    }
  }

  return {
    datasets,
    selectedId,
    loading,
    loadStatus,
    loadError,
    discoveryError,
    origin,
    refreshing,
    catalogDirectory,
    choosingCatalog,
    refreshCatalogDirectory,
    selectCatalogDirectory,
    selectedDataset,
    refreshDatasets,
    refreshCurrentOrigin,
    startLoad,
  };
}
