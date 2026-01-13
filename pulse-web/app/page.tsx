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
import Header from "./components/Header";
import Sidebar from "./components/Sidebar";
import Modal from "./components/Modal";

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
  ai_explanation: string;
  // Legacy field (deprecated)
  lag_ms: number;
}

interface DataPoint {
  time: string;
  registry_size: number;
}

interface Agent {
  id: string;
  name: string;
  priority: number;
  registered_at: number;
  queued_transactions: number;
  total_executions?: number;
  success_rate?: number;
  last_execution_time?: number;
  reputation_score?: number;
}

interface LeaderboardEntry {
  id: string;
  name: string;
  reputation_score: number;
  total_executions: number;
  successful_executions: number;
  failed_executions: number;
  success_rate: number;
  queued_transactions: number;
  registered_at: number;
  last_execution_time?: number;
}

interface AgentListResponse {
  agents: Agent[];
  total_agents: number;
  total_queue_size: number;
}

interface QueueStatusResponse {
  agent_id: string;
  queue_size: number;
  position: number;
  oldest_transaction_age_ms: number;
  ai_recommendation: string;
  execution_paused: boolean;
}

// --- Main Dashboard ---

// API URL from environment variable (for production) or localhost (for development)
const API_URL = process.env.NEXT_PUBLIC_API_URL || "http://localhost:8080";

export default function Home() {
  const [data, setData] = useState<PulseStatus | null>(null);
  const [history, setHistory] = useState<DataPoint[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [selectedNetwork, setSelectedNetwork] = useState<string>("devnet");
  const [isInitialLoad, setIsInitialLoad] = useState(true);
  const [agents, setAgents] = useState<Agent[]>([]);
  const [totalQueueSize, setTotalQueueSize] = useState(0);
  const [agentForm, setAgentForm] = useState({ id: "", name: "", priority: 5 });
  const [registering, setRegistering] = useState(false);
  const [leaderboard, setLeaderboard] = useState<LeaderboardEntry[]>([]);
  const [activeSection, setActiveSection] = useState<string>("overview");
  const [sidebarOpen, setSidebarOpen] = useState(false);
  const [modal, setModal] = useState<{
    isOpen: boolean;
    title: string;
    message: string;
    type: "info" | "success" | "error" | "warning";
    onConfirm?: () => void;
  }>({
    isOpen: false,
    title: "",
    message: "",
    type: "info",
  });
  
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
        const res = await fetch(`${API_URL}/status`);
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

  // Poll Agents List and Leaderboard
  useEffect(() => {
    const interval = setInterval(async () => {
      try {
        if (activeSection === "agents" || activeSection === "leaderboard") {
          const res = await fetch(`${API_URL}/agents`);
          if (res.ok) {
            const json: AgentListResponse = await res.json();
            setAgents(json.agents);
            setTotalQueueSize(json.total_queue_size);
          }
          // Fetch leaderboard
          const leaderboardRes = await fetch(`${API_URL}/agents/leaderboard`);
          if (leaderboardRes.ok) {
            const leaderboardData = await leaderboardRes.json();
            setLeaderboard(leaderboardData.leaderboard || []);
          }
        }
      } catch (err) {
        // Silently fail - agents list is optional
      }
    }, 2000); // Poll every 2 seconds

    return () => clearInterval(interval);
  }, [activeSection]);

  // Chaos Toggle Handler
  const toggleChaos = async () => {
    try {
      await fetch("http://localhost:8080/simulate", { method: "POST" });
    } catch (e) {
      console.error("Failed to toggle chaos");
    }
  };

  // Agent Registration Handler
  const deleteAgent = async (agentId: string) => {
    setModal({
      isOpen: true,
      title: "DELETE AGENT",
      message: `Delete agent "${agentId}"? This will also remove all queued transactions.`,
      type: "warning",
      onConfirm: async () => {
        setModal({ ...modal, isOpen: false });
        try {
          const res = await fetch(`http://localhost:8080/agents/${agentId}`, {
            method: "DELETE",
          });
          
          if (!res.ok) {
            const error = await res.json();
            setModal({
              isOpen: true,
              title: "ERROR",
              message: error.error || "Failed to delete agent",
              type: "error",
            });
            return;
          }
          
          // Refresh agent list
          const agentsRes = await fetch(`${API_URL}/agents`);
          if (agentsRes.ok) {
            const agentsData: AgentListResponse = await agentsRes.json();
            setAgents(agentsData.agents);
            setTotalQueueSize(agentsData.total_queue_size);
          }
          setModal({
            isOpen: true,
            title: "SUCCESS",
            message: `Agent "${agentId}" deleted successfully.`,
            type: "success",
          });
        } catch (err) {
          setModal({
            isOpen: true,
            title: "ERROR",
            message: `Error deleting agent: ${err}`,
            type: "error",
          });
        }
      },
    });
  };

  const registerAgent = async () => {
    if (!agentForm.id || !agentForm.name) {
      setModal({
        isOpen: true,
        title: "VALIDATION ERROR",
        message: "Agent ID and Name are required",
        type: "error",
      });
      return;
    }
    
    setRegistering(true);
    try {
      const res = await fetch("http://localhost:8080/agents/register", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          id: agentForm.id,
          name: agentForm.name,
          priority: agentForm.priority,
        }),
      });
      
      const responseData = await res.json();
      if (res.ok) {
        setAgentForm({ id: "", name: "", priority: 5 });
        // Refresh agents list
        const agentsRes = await fetch(`${API_URL}/agents`);
        if (agentsRes.ok) {
          const agentsData: AgentListResponse = await agentsRes.json();
          setAgents(agentsData.agents);
        }
        setModal({
          isOpen: true,
          title: "SUCCESS",
          message: `Agent '${agentForm.name}' registered successfully!`,
          type: "success",
        });
      } else {
        setModal({
          isOpen: true,
          title: "REGISTRATION FAILED",
          message: responseData.error || responseData.message || 'Unknown error',
          type: "error",
        });
      }
    } catch (e) {
      setModal({
        isOpen: true,
        title: "ERROR",
        message: `Error registering agent: ${e}`,
        type: "error",
      });
    } finally {
      setRegistering(false);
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
      <>
        <Modal
          isOpen={modal.isOpen}
          onClose={() => setModal({ ...modal, isOpen: false })}
          title={modal.title}
          message={modal.message}
          type={modal.type}
          onConfirm={modal.onConfirm}
          showCancel={modal.type === "warning"}
        />
        <div className="min-h-screen flex items-center justify-center font-mono text-white bg-black">
          <div className="text-center">
            <div className="text-lg mb-2">INITIALIZING PULSE CORE</div>
            <div className="cursor-blink inline-block"></div>
          </div>
        </div>
      </>
    );
  }

  const statusText = error ? "OFFLINE" : data?.status || "UNKNOWN";

  // Render Overview Section
  const renderOverview = () => (
    <div className="space-y-6">
      {/* Status Section */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        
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
              <div className={`text-5xl md:text-6xl font-bold mb-3 text-center tracking-wider ${
                statusText === "GO" ? "text-green-400" :
                statusText === "STOP" ? "text-red-400" :
                "text-yellow-400"
              }`}>
                {statusText}
              </div>
              <div className={`text-sm text-center ${
                data?.network_pulse === "STABLE" ? "text-green-400 opacity-70" :
                data?.network_pulse === "CONGESTED" ? "text-red-400 opacity-70" :
                "text-yellow-400 opacity-70"
              }`}>
                [{data?.network_pulse}]
              </div>
            {data?.status === "STOP" && (
                <div className="mt-6 pt-6 border-t border-white text-center">
                  <div className="text-sm font-bold mb-2">⚠ BACKPRESSURE DETECTED</div>
                  <div className="text-xs opacity-70">HALT ALL AGENTS</div>
                </div>
            )}
          </>
        )}
        </div>

        {/* AI Prediction Card */}
        <div className="lg:col-span-2 border border-white p-4 md:p-6">
          <div className="text-xs uppercase opacity-70 mb-4">AI PREDICTION</div>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            <div>
              <div className="text-xs opacity-70 mb-2">PREDICTED GAP (15s)</div>
              <div className="text-3xl font-bold">{data?.predicted_block_gap ?? 0} <span className="text-sm opacity-70">blocks</span></div>
            </div>
            <div>
              <div className="text-xs opacity-70 mb-2">CONGESTION PROBABILITY</div>
              <div className="text-3xl font-bold">{((data?.congestion_probability ?? 0) * 100).toFixed(1)}<span className="text-sm opacity-70">%</span></div>
            </div>
            <div>
              <div className="text-xs opacity-70 mb-2">AI RECOMMENDATION</div>
              <div className={`text-3xl font-bold ${
                data?.ai_recommendation === "EXECUTE" ? "text-green-400" :
                data?.ai_recommendation === "WAIT" ? "text-yellow-400" :
                "text-red-400"
              }`}>
                {data?.ai_recommendation || "EXECUTE"}
              </div>
            </div>
          </div>
          {data?.ai_explanation && (
            <div className="mt-4 pt-4 border-t border-white/30">
              <div className="text-xs uppercase opacity-70 mb-2">AI EXPLANATION</div>
              <div className="text-xs opacity-70 leading-relaxed">{data.ai_explanation}</div>
            </div>
          )}
          <div className="mt-4 pt-4 border-t border-white text-xs opacity-70">
            ML-powered prediction using ensemble models (EMA, regression, momentum) with multi-factor analysis. Explanations generated by LLM.
          </div>
        </div>
      </div>

      {/* Metrics Grid */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        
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
            {data?.gap_velocity?.toFixed(2) ?? "0.00"}<span className="text-sm ml-2 opacity-70">blk/s</span>
          </div>
          <div className="text-xs opacity-70">
            {data?.gap_velocity && data.gap_velocity > 0 ? "Gap growing" : data?.gap_velocity && data.gap_velocity < 0 ? "Gap shrinking" : "Stable"}
          </div>
        </div>
      </div>

      {/* Block Heights - Full Width */}
      <div className="border border-white p-4 md:p-6">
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

        {/* Network Info */}
        <div className="border border-white p-4 md:p-6">
          <div className="text-xs uppercase opacity-70 mb-4">NETWORK</div>
          <div className="space-y-3 text-xs">
            <div>
              <div className="opacity-70 mb-1">CURRENT NETWORK:</div>
              <div className="text-lg font-bold">DEVNET</div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );

  // Render Metrics Section
  const renderMetrics = () => (
    <div className="space-y-6">
      <div className="text-xs uppercase opacity-70 mb-4">NETWORK METRICS</div>
      
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        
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
            {data?.gap_velocity?.toFixed(2) ?? "0.00"}<span className="text-sm ml-2 opacity-70">blk/s</span>
          </div>
          <div className="text-xs opacity-70">
            {data?.gap_velocity && data.gap_velocity > 0 ? "Gap growing" : data?.gap_velocity && data.gap_velocity < 0 ? "Gap shrinking" : "Stable"}
          </div>
        </div>
      </div>
    </div>
  );

  // Render Charts Section
  const renderCharts = () => (
    <div className="space-y-6">
      <div className="border border-white p-4 md:p-6">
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
    </div>
  );

  // Render Leaderboard Section
  const renderLeaderboard = () => (
    <div className="space-y-6">
      <div className="border border-white p-6">
        <div className="text-lg font-bold mb-6 uppercase">Agent Leaderboard</div>
        <div className="text-xs opacity-70 mb-4">
          Agents ranked by reputation score. Reputation is calculated from success rate (60%), transaction volume (30%), and uptime (10%).
        </div>
        
        {leaderboard.length === 0 ? (
          <div className="text-center py-12 text-white/50">
            No agents registered yet. Register agents to see the leaderboard.
          </div>
        ) : (
          <div className="space-y-3">
            {leaderboard.map((agent, index) => {
              const rank = index + 1;
              const getRankBadge = () => {
                if (rank === 1) return "🥇";
                if (rank === 2) return "🥈";
                if (rank === 3) return "🥉";
                return `#${rank}`;
              };
              
              const getReputationColor = (score: number) => {
                if (score >= 80) return "text-green-400";
                if (score >= 60) return "text-yellow-400";
                if (score >= 40) return "text-orange-400";
                return "text-red-400";
              };
              
              return (
                <div key={agent.id} className="border border-white p-4 hover:bg-white/5 transition-colors">
                  <div className="flex items-center justify-between flex-wrap gap-4">
                    <div className="flex items-center gap-4 flex-1 min-w-0">
                      <div className="text-2xl font-bold w-12 text-center">
                        {getRankBadge()}
                      </div>
                      <div className="flex-1 min-w-0">
                        <div className="font-bold text-lg truncate">{agent.name}</div>
                        <div className="text-xs opacity-70 truncate">ID: {agent.id}</div>
                      </div>
                    </div>
                    
                    <div className="flex items-center gap-6 flex-wrap">
                      <div className="text-center">
                        <div className={`text-2xl font-bold ${getReputationColor(agent.reputation_score)}`}>
                          {agent.reputation_score.toFixed(1)}
                        </div>
                        <div className="text-xs opacity-70">Reputation</div>
                      </div>
                      
                      <div className="text-center">
                        <div className="text-lg font-bold">{agent.total_executions}</div>
                        <div className="text-xs opacity-70">Executions</div>
                      </div>
                      
                      <div className="text-center">
                        <div className="text-lg font-bold">
                          {(agent.success_rate * 100).toFixed(1)}%
                        </div>
                        <div className="text-xs opacity-70">Success</div>
                      </div>
                      
                      <div className="text-center">
                        <div className="text-lg font-bold">{agent.queued_transactions}</div>
                        <div className="text-xs opacity-70">Queued</div>
                      </div>
                    </div>
                  </div>
                  
                  <div className="mt-3 pt-3 border-t border-white/30 flex gap-6 text-xs opacity-70">
                    <div>Successful: {agent.successful_executions}</div>
                    <div>Failed: {agent.failed_executions}</div>
                    {agent.last_execution_time && (
                      <div>
                        Last: {new Date(agent.last_execution_time * 1000).toLocaleTimeString()}
                      </div>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );

  // Render Agents Section
  const renderAgents = () => (
    <div className="space-y-6">
      <div className="border border-white p-4 md:p-6">
        <div className="text-xs uppercase opacity-70 mb-4">AGENT EXECUTION GATEWAY</div>
        
        {/* Registration Form */}
        <div className="grid grid-cols-1 md:grid-cols-4 gap-4 mb-6 pb-6 border-b border-white">
          <div>
            <div className="text-xs opacity-70 mb-1">AGENT ID</div>
            <input
              type="text"
              value={agentForm.id}
              onChange={(e) => setAgentForm({ ...agentForm, id: e.target.value })}
              placeholder="arbitrage_bot_1"
              className="w-full bg-black border border-white px-3 py-2 text-white text-sm font-mono focus:outline-none focus:bg-white focus:text-black"
            />
          </div>
          <div>
            <div className="text-xs opacity-70 mb-1">NAME</div>
            <input
              type="text"
              value={agentForm.name}
              onChange={(e) => setAgentForm({ ...agentForm, name: e.target.value })}
              placeholder="Arbitrage Bot"
              className="w-full bg-black border border-white px-3 py-2 text-white text-sm font-mono focus:outline-none focus:bg-white focus:text-black"
            />
          </div>
          <div>
            <div className="text-xs opacity-70 mb-1">PRIORITY (1-10)</div>
            <input
              type="number"
              min="1"
              max="10"
              value={agentForm.priority}
              onChange={(e) => setAgentForm({ ...agentForm, priority: parseInt(e.target.value) || 5 })}
              className="w-full bg-black border border-white px-3 py-2 text-white text-sm font-mono focus:outline-none focus:bg-white focus:text-black"
            />
          </div>
          <div className="flex items-end">
            <button
              onClick={registerAgent}
              disabled={registering}
              className="w-full border-2 border-white p-2 font-bold text-xs uppercase hover:bg-white hover:text-black transition-all disabled:opacity-50"
            >
              {registering ? "REGISTERING..." : "REGISTER AGENT"}
            </button>
          </div>
        </div>

        {/* Agents List */}
        <div>
          <div className="flex justify-between items-center mb-4">
            <div className="text-xs uppercase opacity-70">
              REGISTERED AGENTS ({agents.length}) | TOTAL QUEUE: {totalQueueSize}
            </div>
            <div className="text-xs opacity-50">
              AI RECOMMENDATION: {data?.ai_recommendation || "EXECUTE"}
            </div>
          </div>
          
          {agents.length === 0 ? (
            <div className="text-center py-8 text-sm opacity-70">
              NO AGENTS REGISTERED. REGISTER AN AGENT TO START USING THE EXECUTION GATEWAY.
            </div>
          ) : (
            <div className="space-y-3">
              {agents.map((agent) => (
                <div key={agent.id} className="border border-white p-4">
                  <div className="flex flex-col md:flex-row md:justify-between md:items-center gap-4">
                    <div className="flex-1">
                      <div className="flex items-center gap-3 mb-2">
                        <div className="text-sm font-bold">{agent.name}</div>
                        <div className="text-xs opacity-70">({agent.id})</div>
                        <div className="text-xs opacity-50">Priority: {agent.priority}/10</div>
                      </div>
                      <div className="text-xs opacity-50">
                        Registered: {new Date(agent.registered_at * 1000).toLocaleString()}
                      </div>
                    </div>
                    <div className="flex items-center gap-4">
                      <div className="text-right">
                        <div className="text-xs opacity-70 mb-1">QUEUED TX</div>
                        <div className="text-lg font-bold">{agent.queued_transactions}</div>
                      </div>
                      <button
                        onClick={() => deleteAgent(agent.id)}
                        className="border border-red-400 text-red-400 px-3 py-1.5 text-xs uppercase hover:bg-red-400 hover:text-black transition-all font-mono"
                        title="Delete agent"
                      >
                        DELETE
                      </button>
                      <div className="flex flex-col gap-2">
                        <button
                          onClick={async () => {
                            // Submit a test transaction (simulated - no signed_transaction)
                            try {
                              const res = await fetch(`http://localhost:8080/agents/${agent.id}/execute`, {
                                method: "POST",
                                headers: { "Content-Type": "application/json" },
                                body: JSON.stringify({
                                  transaction_data: JSON.stringify({ test: true, timestamp: Date.now() }),
                                  priority: agent.priority,
                                  resources: ["test_resource"],
                                  // Note: No signed_transaction = simulation mode
                                }),
                              });
                              const result = await res.json();
                              if (res.ok) {
                                alert(`Transaction queued! ID: ${result.transaction_id}\nPosition: ${result.queue_position}\n\nNote: This is a simulated transaction. Connect wallet for real execution.`);
                              } else {
                                alert(`Failed: ${result.error || 'Unknown error'}`);
                              }
                            } catch (e) {
                              alert(`Error: ${e}`);
                            }
                          }}
                          className="border border-white px-4 py-2 text-xs uppercase hover:bg-white hover:text-black transition-all opacity-70"
                        >
                          TEST (SIMULATED)
                        </button>
                        <div className="text-xs opacity-50 text-center">
                          {agent.total_executions !== undefined ? `${agent.total_executions} exec` : ""}
                          {agent.success_rate !== undefined ? ` | ${(agent.success_rate * 100).toFixed(0)}% success` : ""}
                        </div>
                      </div>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );

  // Render Integration Section
  const renderIntegration = () => (
    <div className="space-y-6">
      <div className="border border-white p-4 md:p-6">
        <div className="text-xs uppercase opacity-70 mb-4">INTEGRATION GUIDE</div>
        <div className="space-y-6 text-xs">
          <div>
            <div className="opacity-70 mb-2 font-bold">STATUS API ENDPOINT:</div>
            <code className="block bg-black border border-white p-3 overflow-x-auto text-xs">
              GET http://localhost:8080/status
            </code>
          </div>
          <div>
            <div className="opacity-70 mb-2 font-bold">PYTHON EXAMPLE:</div>
            <pre className="bg-black border border-white p-3 overflow-x-auto text-xs">
{`import requests

status = requests.get("http://localhost:8080/status").json()

# Use AI recommendation for proactive decisions
if status['ai_recommendation'] == "PAUSE":
    raise Exception("AI: Network congestion predicted!")
elif status['ai_recommendation'] == "WAIT":
    print(f"AI suggests waiting. Congestion: {status['congestion_probability']*100:.1f}%")

# Fallback to status check
if status['status'] == "STOP":
    raise Exception(f"Network Congested! Block Gap: {status['block_gap']} blocks")`}
            </pre>
          </div>
          <div>
            <div className="opacity-70 mb-2 font-bold">JAVASCRIPT EXAMPLE:</div>
            <pre className="bg-black border border-white p-3 overflow-x-auto text-xs">
{`const res = await fetch('http://localhost:8080/status');
const status = await res.json();

// Use AI recommendation
if (status.ai_recommendation === 'PAUSE') {
  throw new Error('AI: Congestion predicted!');
} else if (status.ai_recommendation === 'WAIT') {
  console.log('AI suggests waiting. Congestion:', status.congestion_probability * 100 + '%');
}

// Fallback to status check
if (status.status === 'STOP') {
  throw new Error('Network Congested! Block Gap: ' + status.block_gap + ' blocks');
}`}
            </pre>
          </div>
          <div className="pt-4 border-t border-white">
            <div className="opacity-70 mb-2 font-bold">CORE ENDPOINTS:</div>
            <div className="space-y-2 mt-2">
              <code className="block bg-black border border-white p-2">GET /status</code>
              <code className="block bg-black border border-white p-2">GET /ai/decisions</code>
              <code className="block bg-black border border-white p-2">POST /simulate</code>
              <code className="block bg-black border border-white p-2">POST /network</code>
            </div>
          </div>
          <div className="pt-4 border-t border-white">
            <div className="opacity-70 mb-2 font-bold">AGENT EXECUTION GATEWAY ENDPOINTS:</div>
            <div className="space-y-2 mt-2">
              <code className="block bg-black border border-white p-2">POST /agents/register</code>
              <code className="block bg-black border border-white p-2">DELETE /agents/:id</code>
              <code className="block bg-black border border-white p-2">POST /agents/:id/execute</code>
              <code className="block bg-black border border-white p-2">POST /agents/:id/cancel</code>
              <code className="block bg-black border border-white p-2">GET /agents/:id/queue</code>
              <code className="block bg-black border border-white p-2">GET /agents/:id/health</code>
              <code className="block bg-black border border-white p-2">GET /agents/:id/conflicts</code>
              <code className="block bg-black border border-white p-2">GET /agents</code>
            </div>
          </div>
        </div>
      </div>
    </div>
  );

  return (
    <div className="min-h-screen bg-black text-white font-mono">
      <Sidebar 
        activeSection={activeSection} 
        onSectionChange={setActiveSection}
        isOpen={sidebarOpen}
        onClose={() => setSidebarOpen(false)}
      />
      <Header 
        onMenuToggle={() => setSidebarOpen(!sidebarOpen)}
      />
      
      <main className="lg:pl-64 p-6 md:p-8 lg:p-10">
        {/* Render Active Section */}
        {activeSection === "overview" && renderOverview()}
        {activeSection === "charts" && renderCharts()}
        {activeSection === "agents" && renderAgents()}
        {activeSection === "leaderboard" && renderLeaderboard()}
        {activeSection === "integration" && renderIntegration()}

        {/* Footer */}
        <div className="mt-8 pt-6 border-t border-white text-xs text-center opacity-50">
          PULSE v1.0.0 | MULTIVERSX SUPERNOVA MONITOR | {new Date().getFullYear()}
        </div>
    </main>
    </div>
  );
}