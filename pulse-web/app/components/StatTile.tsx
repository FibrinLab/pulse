"use client";

interface StatTileProps {
  title: string;
  value: string | number;
  subtitle?: string;
  trend?: 'up' | 'down' | 'neutral';
}

export default function StatTile({ title, value, subtitle, trend }: StatTileProps) {
  return (
    <div className="border border-black bg-white p-5 hover:border-black/60 transition-colors font-mono">
      <div className="text-xs uppercase opacity-70 mb-3">{title}</div>
      <div className="text-2xl md:text-3xl font-bold mb-2">{value}</div>
      {subtitle && (
        <div className="text-xs opacity-60 flex items-center gap-2">
          {trend === 'up' && <span>▲</span>}
          {trend === 'down' && <span>▼</span>}
          {trend === 'neutral' && <span>●</span>}
          {subtitle}
        </div>
      )}
    </div>
  );
}