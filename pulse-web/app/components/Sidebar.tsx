"use client";

interface SidebarProps {
  activeSection: string;
  onSectionChange: (section: string) => void;
  isOpen: boolean;
  onClose: () => void;
}

export default function Sidebar({ activeSection, onSectionChange, isOpen, onClose }: SidebarProps) {
  const menuItems = [
    { id: 'overview', label: 'Overview' },
    { id: 'metrics', label: 'Metrics' },
    { id: 'charts', label: 'Charts' },
    { id: 'integration', label: 'Integration' },
  ];

  const handleItemClick = (id: string) => {
    onSectionChange(id);
    onClose();
  };

  return (
    <>
      {/* Mobile Overlay */}
      {isOpen && (
        <div 
          className="fixed inset-0 bg-black/50 z-40 lg:hidden"
          onClick={onClose}
        />
      )}

      {/* Sidebar */}
      <aside className={`
        fixed top-0 left-0 h-full w-64 bg-white border-r border-black
        z-50 p-6 font-mono
        transform transition-transform duration-300 ease-in-out
        lg:translate-x-0
        ${isOpen ? 'translate-x-0' : '-translate-x-full'}
      `}>
        <div className="mb-8">
          <div className="text-xl font-bold mb-1">PULSE</div>
          <div className="text-xs opacity-70">Supernova Monitor</div>
        </div>
        
        <nav className="space-y-1">
          {menuItems.map((item) => (
            <button
              key={item.id}
              onClick={() => handleItemClick(item.id)}
              className={`
                w-full text-left px-4 py-2.5 rounded
                transition-all text-sm
                ${activeSection === item.id
                  ? 'bg-black text-white font-semibold'
                  : 'text-black hover:bg-gray-100'
                }
              `}
            >
              {item.label}
            </button>
          ))}
        </nav>

        <div className="absolute bottom-6 left-6 right-6">
          <div className="text-xs opacity-60 border-t border-black pt-4">
            <div>v1.0.0</div>
            <div className="mt-1">Net: Devnet</div>
          </div>
        </div>
      </aside>
    </>
  );
}