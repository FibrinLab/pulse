"use client";

interface ModalProps {
  isOpen: boolean;
  onClose: () => void;
  title: string;
  message: string;
  type?: "info" | "success" | "error" | "warning";
  confirmText?: string;
  showCancel?: boolean;
  onConfirm?: () => void;
}

export default function Modal({
  isOpen,
  onClose,
  title,
  message,
  type = "info",
  confirmText = "OK",
  showCancel = false,
  onConfirm,
}: ModalProps) {
  if (!isOpen) return null;

  const handleConfirm = () => {
    if (onConfirm) {
      onConfirm();
    } else {
      onClose();
    }
  };

  const typeColors = {
    info: "border-white text-white",
    success: "border-green-400 text-green-400",
    error: "border-red-400 text-red-400",
    warning: "border-yellow-400 text-yellow-400",
  };

  const buttonColors = {
    info: "bg-white text-black hover:bg-gray-200",
    success: "bg-green-400 text-black hover:bg-green-500",
    error: "bg-red-400 text-black hover:bg-red-500",
    warning: "bg-yellow-400 text-black hover:bg-yellow-500",
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 backdrop-blur-sm">
      <div className="relative w-full max-w-md mx-4">
        <div className={`border-2 ${typeColors[type]} bg-black p-6`}>
          <div className="flex justify-between items-start mb-4">
            <h2 className="text-lg font-bold uppercase">{title}</h2>
            <button
              onClick={onClose}
              className="text-white/70 hover:text-white transition-colors text-xl leading-none"
              aria-label="Close"
            >
              ×
            </button>
          </div>
          <div className="text-sm opacity-90 whitespace-pre-line mb-6">{message}</div>
          <div className="flex gap-3 justify-end">
            {showCancel && (
              <button
                onClick={onClose}
                className="border border-white px-4 py-2 text-xs uppercase hover:bg-white hover:text-black transition-all font-mono"
              >
                CANCEL
              </button>
            )}
            <button
              onClick={handleConfirm}
              className={`${buttonColors[type]} px-4 py-2 text-xs uppercase font-bold transition-all font-mono`}
            >
              {confirmText}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
