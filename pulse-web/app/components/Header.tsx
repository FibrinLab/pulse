"use client";

interface HeaderProps {
  onMenuToggle: () => void;
  walletAddress?: string | null;
  onConnectWallet?: () => void;
  onDisconnectWallet?: () => void;
  isConnecting?: boolean;
}

export default function Header({ onMenuToggle, walletAddress, onConnectWallet, onDisconnectWallet, isConnecting }: HeaderProps) {
  return (
    <header className="sticky top-0 z-30 bg-black border-b border-white">
      <div className="flex items-center justify-between p-4 lg:pl-72">
        <button
          onClick={onMenuToggle}
          className="lg:hidden text-white p-2 hover:bg-white/10 rounded transition-colors"
          aria-label="Toggle menu"
        >
          <div className="space-y-1.5 w-6">
            <div className="h-0.5 bg-white"></div>
            <div className="h-0.5 bg-white"></div>
            <div className="h-0.5 bg-white"></div>
          </div>
        </button>
        
        <div className="flex-1 text-center lg:text-left lg:ml-0 ml-4">
          <div className="text-lg font-bold text-white">PULSE</div>
          <div className="text-xs opacity-70 text-white">Supernova Execution Lag Monitor</div>
        </div>

        <div className="flex items-center gap-4">
          {walletAddress ? (
            <div className="flex items-center gap-3">
              <div className="text-xs opacity-70 text-white font-mono">
                <div>WALLET: <span className="opacity-100">{walletAddress.substring(0, 6)}...{walletAddress.substring(38)}</span></div>
              </div>
              {onDisconnectWallet && (
                <button
                  onClick={onDisconnectWallet}
                  className="border border-white px-2 py-1 text-xs uppercase hover:bg-white hover:text-black transition-all font-mono"
                  title="Disconnect Wallet"
                >
                  DISCONNECT
                </button>
              )}
            </div>
          ) : (
            onConnectWallet && (
              <button
                onClick={onConnectWallet}
                disabled={isConnecting}
                className="border border-white px-3 py-1.5 text-xs uppercase hover:bg-white hover:text-black transition-all disabled:opacity-50 font-mono"
              >
                {isConnecting ? "CONNECTING..." : "CONNECT WALLET"}
              </button>
            )
          )}
          <div className="hidden md:block text-xs opacity-70 text-white">
            {new Date().toLocaleTimeString([], { hour12: false })}
          </div>
        </div>
      </div>
    </header>
  );
}