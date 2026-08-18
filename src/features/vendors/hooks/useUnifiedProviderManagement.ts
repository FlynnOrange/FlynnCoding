import { useState, useCallback, useEffect } from "react";
import type { UnifiedProviderConfig, UnifiedEngine } from "../types";
import {
  getUnifiedProviders,
  addUnifiedProvider,
  updateUnifiedProvider,
  deleteUnifiedProvider,
  switchUnifiedProvider,
} from "../../../services/tauri";

export interface UnifiedProviderDialogState {
  isOpen: boolean;
  provider: UnifiedProviderConfig | null;
}

export interface UnifiedDeleteConfirmState {
  isOpen: boolean;
  provider: UnifiedProviderConfig | null;
}

export function useUnifiedProviderManagement() {
  const [providers, setProviders] = useState<UnifiedProviderConfig[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [providerDialog, setProviderDialog] =
    useState<UnifiedProviderDialogState>({
      isOpen: false,
      provider: null,
    });

  const [deleteConfirm, setDeleteConfirm] =
    useState<UnifiedDeleteConfirmState>({
      isOpen: false,
      provider: null,
    });

  const loadProviders = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const list = await getUnifiedProviders();
      setProviders(list);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadProviders();
  }, [loadProviders]);

  const handleAddProvider = useCallback(() => {
    setProviderDialog({ isOpen: true, provider: null });
  }, []);

  const handleEditProvider = useCallback(
    (provider: UnifiedProviderConfig) => {
      setProviderDialog({ isOpen: true, provider });
    },
    [],
  );

  const handleCloseDialog = useCallback(() => {
    setProviderDialog({ isOpen: false, provider: null });
  }, []);

  const handleSaveProvider = useCallback(
    async (provider: UnifiedProviderConfig) => {
      if (!provider.name.trim()) return false;
      const isAdding = !providerDialog.provider;

      try {
        if (isAdding) {
          const newProvider: UnifiedProviderConfig = {
            ...provider,
            id:
              crypto.randomUUID?.() ?? Date.now().toString(),
          };
          await addUnifiedProvider(newProvider);
        } else {
          const existingId = providerDialog.provider!.id;
          await updateUnifiedProvider(existingId, provider);
        }

        setProviderDialog({ isOpen: false, provider: null });
        await loadProviders();
        return true;
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
        return false;
      }
    },
    [providerDialog.provider, loadProviders],
  );

  const handleSwitchProvider = useCallback(
    async (id: string, engine: UnifiedEngine) => {
      try {
        await switchUnifiedProvider(id, engine);
        await loadProviders();
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      }
    },
    [loadProviders],
  );

  const handleDeleteProvider = useCallback(
    (provider: UnifiedProviderConfig) => {
      setDeleteConfirm({ isOpen: true, provider });
    },
    [],
  );

  const confirmDeleteProvider = useCallback(async () => {
    const provider = deleteConfirm.provider;
    if (!provider) return;

    try {
      await deleteUnifiedProvider(provider.id);
      await loadProviders();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
    setDeleteConfirm({ isOpen: false, provider: null });
  }, [deleteConfirm.provider, loadProviders]);

  const cancelDeleteProvider = useCallback(() => {
    setDeleteConfirm({ isOpen: false, provider: null });
  }, []);

  return {
    providers,
    loading,
    error,
    providerDialog,
    deleteConfirm,
    loadProviders,
    handleAddProvider,
    handleEditProvider,
    handleCloseDialog,
    handleSaveProvider,
    handleSwitchProvider,
    handleDeleteProvider,
    confirmDeleteProvider,
    cancelDeleteProvider,
  };
}

export type UseUnifiedProviderManagementReturn = ReturnType<
  typeof useUnifiedProviderManagement
>;
