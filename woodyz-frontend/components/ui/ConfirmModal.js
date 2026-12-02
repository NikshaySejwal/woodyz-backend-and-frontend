import { useEffect, useState } from 'react';

/**
 * Lightweight reusable confirmation modal.
 * Supports standard confirm and optional typed-keyword confirmation for irreversible actions.
 */
export default function ConfirmModal({
  isOpen,
  title,
  message,
  confirmLabel = 'Confirm',
  cancelLabel = 'Cancel',
  confirmKeyword = '',
  danger = true,
  loading = false,
  onConfirm,
  onCancel,
}) {
  const [typed, setTyped] = useState('');

  useEffect(() => {
    if (!isOpen) {
      setTyped('');
      return;
    }
    const onKeyDown = (e) => {
      if (e.key === 'Escape' && !loading) onCancel?.();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [isOpen, loading, onCancel]);

  if (!isOpen) return null;

  const keywordRequired = confirmKeyword.trim().length > 0;
  const canConfirm = !loading && (!keywordRequired || typed.trim() === confirmKeyword.trim());

  return (
    <div
      className="fixed inset-0 z-[110] flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="confirm-modal-title"
    >
      <div
        className="absolute inset-0 bg-charcoal/50 backdrop-blur-sm"
        onClick={() => !loading && onCancel?.()}
      />
      <div className="relative z-10 w-full max-w-md bg-white border-4 border-charcoal rounded-[32px] p-8 shadow-[10px_10px_0px_0px_#3A322B]">
        <h2 id="confirm-modal-title" className="font-display text-2xl font-black text-charcoal mb-3">
          {title}
        </h2>
        <p className="text-sm font-bold text-charcoal/70 leading-relaxed mb-6">{message}</p>

        {keywordRequired && (
          <div className="mb-6">
            <label
              htmlFor="confirm-modal-keyword"
              className="block text-xs font-black uppercase tracking-widest text-charcoal/60 mb-2"
            >
              Type <span className="text-red-600">{confirmKeyword}</span> to confirm
            </label>
            <input
              id="confirm-modal-keyword"
              type="text"
              value={typed}
              onChange={(e) => setTyped(e.target.value)}
              placeholder={confirmKeyword}
              className="w-full px-4 py-3 rounded-xl border-2 border-charcoal bg-cream font-bold text-charcoal focus:outline-none focus:ring-2 focus:ring-cedar"
            />
          </div>
        )}

        <div className="flex flex-col-reverse sm:flex-row gap-3 justify-end">
          <button
            type="button"
            disabled={loading}
            onClick={onCancel}
            className="min-h-[44px] px-6 py-3 rounded-2xl border-2 border-charcoal bg-white text-charcoal font-black text-xs uppercase tracking-widest hover:bg-cream transition-colors disabled:opacity-50"
          >
            {cancelLabel}
          </button>
          <button
            type="button"
            disabled={!canConfirm}
            onClick={onConfirm}
            className={`min-h-[44px] btn-pop px-6 py-3 rounded-2xl border-2 border-charcoal font-black text-xs uppercase tracking-widest text-white disabled:opacity-50 ${
              danger ? 'bg-red-600' : 'bg-cedar'
            }`}
          >
            {loading ? 'Processing...' : confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
