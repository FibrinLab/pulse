"use client";

import { useEffect, useState } from "react";
import { 
  LineChart, 
  Line, 
  XAxis, 
  YAxis, 
  Tooltip, 
  ResponsiveContainer,
  CartesianGrid
} from "recharts";

// --- Types ---

interface PulseStatus {
  status: "GO" | "STOP" | "WARNING";
  block_gap: number;          // Primary metric: proposed - executed blocks
  registry_size: number;      // Secondary metric: unmatched shard blocks waiting
  gap_velocity: number;       // Rate of change: blocks/second
  network_pulse: string;
  last_proposed_block: number;
  last_executed_block: number;
  is_chaos_mode: boolean;
  network: string;
  // AI Prediction Fields
  predicted_block_gap: number;
  congestion_probability: number;
  ai_recommendation: string;
  // Legacy field (deprecated)
  lag_ms: number;
}

interface DataPoint {
  time: string;
  registry_size: number;
}

// --- Main Dashboard ---

export default function Home() {
  const [data, setData] = useState<PulseStatus | null>(null);
  const [history, setHistory] = useState<DataPoint[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [selectedNetwork, setSelectedNetwork] = useState<string>("devnet");
  const [isInitialLoad, setIsInitialLoad] = useState(true);
  
  // Initial network sync (only on first load)
  useEffect(() => {
    if (data && isInitialLoad && data.network) {
      setSelectedNetwork(data.network);
      setIsInitialLoad(false);
    }
  }, [data, isInitialLoad]);
  
  // Polling Effect
  useEffect(() => {
    const interval = setInterval(async () => {
      try {
        const res = await fetch("http://localhost:8080/status");
        if (!res.ok) throw new Error("Connection Refused");
        const json: PulseStatus = await res.json();
        
        setData(json);
        setError(null);

        // Update Chart History (tracking registry_size - the backlog of unmatched blocks)
        setHistory(prev => {
          const now = new Date().toLocaleTimeString([], { hour12: false, hour: "2-digit", minute: "2-digit", second: "2-digit" });
          const newPoint = { time: now, registry_size: json.registry_size };
          const newHistory = [...prev, newPoint];
          if (newHistory.length > 50) newHistory.shift();
          return newHistory;
        });

      } catch (err) {
        setError("CONNECTING TO PULSE CORE...");
      }
    }, 500);

    return () => clearInterval(interval);
  }, []);

  // Chaos Toggle Handler
  const toggleChaos = async () => {
    try {
      await fetch("http://localhost:8080/simulate", { method: "POST" });
    } catch (e) {
      console.error("Failed to toggle chaos");
    }
  };

  // Network Switch Handler
  const switchNetwork = async (network: string) => {
    const networkLower = network.toLowerCase();
    
    // Update UI immediately to prevent dropdown flicker
    setSelectedNetwork(networkLower);
    
    try {
      console.log(`[NETWORK] Attempting to switch to ${networkLower.toUpperCase()}`);
      const res = await fetch("http://localhost:8080/network", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ network: networkLower }),
      });
      
      const responseData = await res.json();
      
      if (res.ok) {
        console.log(`[NETWORK] Successfully switched to ${networkLower.toUpperCase()}:`, responseData);
        // Clear history when switching networks
        setHistory([]);
        // Update data state if it exists
        if (data) {
          setData({ ...data, network: networkLower });
        }
      } else {
        console.error("[NETWORK] Failed to switch network:", responseData);
        // Revert UI on error
        setSelectedNetwork(data?.network || "devnet");
        alert(`Failed to switch network: ${responseData.error || 'Unknown error'}`);
      }
    } catch (e) {
      console.error("[NETWORK] Error switching network:", e);
      // Revert UI on error
      setSelectedNetwork(data?.network || "devnet");
      alert(`Error switching network: ${e}`);
    }
  };

  if (!data && !error) {
    return (
      <div className="min-h-screen flex items-center justify-center font-mono text-white bg-black">
        <div className="text-center">
          <div className="text-lg mb-2">INITIALIZING PULSE CORE</div>
          <div className="cursor-blink inline-block"></div>
        </div>
      </div>
    );
  }

  const statusText = error ? "OFFLINE" : data?.status || "UNKNOWN";

  return (
    <main className="min-h-screen bg-black text-white font-mono p-6 md:p-8 lg:p-10">
      
      {/* Header */}
      <div className="mb-8 border-b border-white pb-4">
        <div className="flex flex-col md:flex-row md:justify-between md:items-end gap-4">
          <div>
            <h1 className="text-3xl md:text-4xl font-bold mb-2 tracking-wider">PULSE</h1>
            <div className="text-xs opacity-70">
              SUPERNOVA EXECUTION LAG MONITOR // V.1.0.0
              <span className="cursor-blink ml-1"></span>
            </div>
          </div>
          <div className="text-xs opacity-70 flex flex-col md:flex-row gap-2 md:gap-4 items-start md:items-end">
            <div className="flex items-center gap-2">
              <span>NET:</span>
              <select
                value={selectedNetwork.toUpperCase()}
                onChange={(e) => switchNetwork(e.target.value)}
                className="bg-black border border-white text-white px-2 py-1 text-xs font-mono cursor-pointer hover:bg-white hover:text-black transition-colors"
              >
                <option value="devnet">DEVNET</option>
                <option value="testnet">TESTNET</option>
                <option value="mainnet">MAINNET</option>
              </select>
            </div>
            <div>UPTIME: {new Date().toLocaleTimeString([], { hour12: false })}</div>
          </div>
        </div>
      </div>

      {/* Status Section */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6 mb-6">
        
        {/* Main Status Card */}
        <div className="lg:col-span-1 border border-white p-6 md:p-8">
          <div className="text-xs uppercase opacity-70 mb-4">NETWORK STATUS</div>
          {error ? (
            <div className="text-center py-8">
              <div className="text-4xl md:text-5xl font-bold mb-2">OFFLINE</div>
              <div className="text-sm opacity-70">{error}</div>
            </div>
          ) : (
            <>
              <div className="text-5xl md:text-6xl font-bold mb-3 text-center tracking-wider">
                {statusText}
              </div>
              <div className="text-sm text-center opacity-70">[{data?.network_pulse}]</div>
              {data?.status === "STOP" && (
                <div className="mt-6 pt-6 border-t border-white text-center">
                  <div className="text-sm font-bold mb-2">⚠ BACKPRESSURE DETECTED</div>
                  <div className="text-xs opacity-70">HALT ALL AGENTS</div>
                </div>
              )}
            </>
          )}
        </div>

        {/* Metrics Grid */}
        <div className="lg:col-span-2 grid grid-cols-1 md:grid-cols-3 gap-4">
          
          {/* Block Gap Metric */}
          <div className="border border-white p-4 md:p-6">
            <div className="text-xs uppercase opacity-70 mb-3">BLOCK GAP</div>
            <div className="text-4xl font-bold mb-3">
              {data?.block_gap ?? 0}<span className="text-sm ml-2 opacity-70">blocks</span>
            </div>
            <div className="mb-2">
              <div className="text-xs mb-1 opacity-70">THRESHOLD: 10 blocks</div>
              <div className="h-1 w-full bg-white/10 overflow-hidden">
                <div 
                  className="h-full bg-white transition-all"
                  style={{ width: `${Math.min(((data?.block_gap || 0) / 10) * 100, 100)}%` }}
                />
              </div>
            </div>
          </div>

          {/* Registry Size Metric */}
          <div className="border border-white p-4 md:p-6">
            <div className="text-xs uppercase opacity-70 mb-3">REGISTRY SIZE</div>
            <div className="text-4xl font-bold mb-3">
              {data?.registry_size ?? 0}<span className="text-sm ml-2 opacity-70">unmatched</span>
            </div>
            <div className="text-xs opacity-70">
              Shard blocks waiting
            </div>
          </div>

          {/* Gap Velocity Metric */}
          <div className="border border-white p-4 md:p-6">
            <div className="text-xs uppercase opacity-70 mb-3">GAP VELOCITY</div>
            <div className="text-4xl font-bold mb-3">
              {(data?.gap_velocity ?? 0).toFixed(2)}<span className="text-sm ml-2 opacity-70">blk/s</span>
            </div>
            <div className="text-xs opacity-70">
              {data?.gap_velocity && data.gap_velocity > 0 
                ? "▲ GAP GROWING" 
                : data?.gap_velocity && data.gap_velocity < 0
                ? "▼ GAP SHRINKING"
                : "─ STABLE"}
            </div>
          </div>

          {/* AI Prediction */}
          <div className="border border-white p-4 md:p-6 md:col-span-3">
            <div className="text-xs uppercase opacity-70 mb-3">AI PREDICTION</div>
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <div>
                <div className="text-xs opacity-70 mb-1">Predicted Gap (15s)</div>
                <div className="text-2xl font-bold">
                  {data?.predicted_block_gap ?? 0}<span className="text-sm ml-1 opacity-70">blocks</span>
                </div>
              </div>
              <div>
                <div className="text-xs opacity-70 mb-1">Congestion Probability</div>
                <div className="text-2xl font-bold">
                  {((data?.congestion_probability ?? 0) * 100).toFixed(1)}<span className="text-sm ml-1 opacity-70">%</span>
                </div>
              </div>
              <div className="flex items-end">
                <div className={`text-lg font-bold ${
                  data?.ai_recommendation === "EXECUTE" ? "text-green-400" :
                  data?.ai_recommendation === "WAIT" ? "text-yellow-400" :
                  "text-red-400"
                }`}>
                  {data?.ai_recommendation ?? "EXECUTE"}
                </div>
              </div>
            </div>
          </div>

        </div>
      </div>

      {/* Block Heights - Full Width */}
      <div className="border border-white p-4 md:p-6 mb-6">
        <div className="text-xs uppercase opacity-70 mb-3">BLOCK HEIGHTS</div>
        <div className="grid grid-cols-2 gap-4">
          <div>
            <div className="text-xs mb-1 opacity-70">PROPOSED</div>
            <div className="text-2xl font-bold">#{data?.last_proposed_block ?? 0}</div>
          </div>
          <div className="text-right">
            <div className="text-xs mb-1 opacity-70">EXECUTED</div>
            <div className="text-2xl font-bold">#{data?.last_executed_block ?? 0}</div>
          </div>
        </div>
        {data && (
          <div className="mt-4 pt-4 border-t border-white text-xs opacity-70">
            GAP: {data.block_gap} blocks | Registry: {data.registry_size} unmatched
          </div>
        )}
      </div>

      {/* Chart Section */}
      <div className="border border-white p-4 md:p-6 mb-6">
        <div className="flex justify-between items-center mb-4">
          <div className="text-xs uppercase opacity-70">REGISTRY SIZE OVER TIME</div>
          <div className="text-xs opacity-50">50s WINDOW</div>
        </div>
        <div className="h-64 md:h-80">
          <ResponsiveContainer width="100%" height="100%">
            <LineChart data={history}>
              <CartesianGrid stroke="#ffffff" strokeDasharray="3 3" strokeOpacity={0.1} />
              <XAxis 
                dataKey="time" 
                stroke="#ffffff" 
                fontSize={10} 
                tick={{ fill: '#ffffff', opacity: 0.6 }}
                strokeOpacity={0.3}
              />
              <YAxis 
                stroke="#ffffff" 
                fontSize={10}
                tick={{ fill: '#ffffff', opacity: 0.6 }}
                strokeOpacity={0.3}
                label={{ value: 'UNMATCHED BLOCKS', angle: -90, position: 'insideLeft', fill: '#ffffff', opacity: 0.7 }}
              />
              <Tooltip 
                contentStyle={{ 
                  backgroundColor: '#000000', 
                  border: '1px solid #ffffff',
                  color: '#ffffff',
                  fontFamily: 'monospace',
                  fontSize: '11px'
                }}
              />
              <Line 
                type="monotone" 
                dataKey="registry_size" 
                stroke="#ffffff" 
                strokeWidth={2} 
                dot={false}
                isAnimationActive={false}
              />
            </LineChart>
          </ResponsiveContainer>
        </div>
      </div>

      {/* Controls Section */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
        
        {/* Chaos Switch */}
        <div className="border border-white p-4 md:p-6">
          <div className="text-xs uppercase opacity-70 mb-4">CHAOS MODE</div>
          <div className="mb-4">
            <div className="text-sm opacity-80 mb-2">
              {data?.is_chaos_mode 
                ? "CHAOS MODE IS ACTIVE - ARTIFICIAL BLOCK GAP INJECTED"
                : "CHAOS MODE IS INACTIVE - MONITORING REAL NETWORK"}
            </div>
          </div>
          <button 
            onClick={toggleChaos}
            className={`
              w-full border-2 border-white p-3 
              font-bold text-xs uppercase
              transition-all
              ${data?.is_chaos_mode 
                ? "bg-white text-black" 
                : "hover:bg-white hover:text-black"}
            `}
          >
            {data?.is_chaos_mode ? "DISABLE CHAOS" : "ENABLE CHAOS"}
          </button>
        </div>

        {/* Dev Corner */}
        <div className="border border-white p-4 md:p-6">
          <div className="text-xs uppercase opacity-70 mb-4">DEV CORNER</div>
          <div className="space-y-3 text-xs">
            <div>
              <div className="opacity-70 mb-1">API ENDPOINT:</div>
              <code className="block bg-black border border-white p-2 overflow-x-auto">
                GET http://localhost:8080/status
              </code>
            </div>
            <div>
              <div className="opacity-70 mb-1">PYTHON:</div>
              <pre className="bg-black border border-white p-2 overflow-x-auto text-xs">
{`import requests
status = requests.get(
  "http://localhost:8080/status"
).json()
# Use AI recommendation
if status['ai_recommendation'] == "PAUSE":
    raise Exception("AI: Network congestion predicted!")
if status['status'] == "STOP":
    raise Exception(f"Network Congested! Block Gap: {status['block_gap']} blocks")`}
              </pre>
            </div>
            <div>
              <div className="opacity-70 mb-1">JAVASCRIPT:</div>
              <pre className="bg-black border border-white p-2 overflow-x-auto text-xs">
{`const res = await fetch(
  'http://localhost:8080/status'
);
const status = await res.json();
// Use AI recommendation
if (status.ai_recommendation === 'PAUSE') {
  throw new Error('AI: Congestion predicted!');
}
if (status.status === 'STOP') {
  throw new Error('Network Congested! Block Gap: ' + status.block_gap + ' blocks');
}`}
              </pre>
            </div>
          </div>
        </div>

      </div>

      {/* Footer */}
      <div className="mt-8 pt-6 border-t border-white text-xs text-center opacity-50">
        PULSE v1.0.0 | MULTIVERSX SUPERNOVA MONITOR | {new Date().getFullYear()}
      </div>

    </main>
  );
}