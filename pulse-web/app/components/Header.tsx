"use client";

interface HeaderProps {
  onMenuToggle: () => void;
}

export default function Header({ onMenuToggle }: HeaderProps) {
  return (
    <header className="sticky top-0 z-30 bg-white border-b border-black">
      <div className="flex items-center justify-between p-4 lg:pl-72">
        <button
          onClick={onMenuToggle}
          className="lg:hidden text-black p-2 hover:bg-gray-100 rounded transition-colors"
          aria-label="Toggle menu"
        >
          <div className="space-y-1.5 w-6">
            <div className="h-0.5 bg-black"></div>
            <div className="h-0.5 bg-black"></div>
            <div className="h-0.5 bg-black"></div>
          </div>
        </button>
        
        <div className="flex-1 text-center lg:text-left lg:ml-0 ml-4">
          <div className="text-lg font-bold">PULSE</div>
          <div className="text-xs opacity-70">Supernova Execution Lag Monitor</div>
        </div>

        <div className="hidden md:block text-xs opacity-70">
          {new Date().toLocaleTimeString([], { hour12: false })}
        </div>
      </div>
    </header>
  );
}