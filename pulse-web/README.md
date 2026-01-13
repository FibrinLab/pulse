# PULSE Web Dashboard

A minimalist, typewriter-styled web dashboard for monitoring MultiversX Supernova network block gap and congestion in real-time.

## Overview

The PULSE Web Dashboard is a Next.js application that visualizes network metrics from the PULSE Core backend. It provides a real-time view of the block gap (difference between proposed and executed blocks) and registry size (unmatched blocks) on the MultiversX Supernova network, helping autonomous agents make informed decisions about when to execute transactions.

## Features

- **Real-Time Monitoring**: Live updates every 500ms from the PULSE Core backend
- **AI-Powered Predictions**: Displays predicted block gap 15 seconds ahead with congestion probability
- **AI Recommendations**: Visual indicator showing AI recommendations (EXECUTE/WAIT/PAUSE)
- **Network Status Display**: Visual indicator showing GO/STOP/WARNING status
- **Block Gap Tracking**: Real-time block gap (proposed - executed) with threshold indicators
- **Registry Size Monitoring**: Shows number of unmatched shard blocks waiting for notarization
- **Gap Velocity Analysis**: Rate of change tracking (blocks/second) to predict congestion trends
- **Block Synchronization**: Monitor proposed vs executed block heights
- **Live Block Gap Chart**: 50-second rolling window visualization
- **Chaos Mode Toggle**: Enable/disable artificial latency injection for testing
- **Dev Corner**: Quick reference code snippets for Python and JavaScript integration with AI features

## Tech Stack

- **Framework**: Next.js 14 (App Router)
- **Language**: TypeScript
- **Styling**: Tailwind CSS
- **Charts**: Recharts
- **Font**: Courier New (Monospace/Typewriter aesthetic)

## Prerequisites

- Node.js 18+ and npm
- PULSE Core backend running on `http://localhost:8080`

## Installation

1. Navigate to the pulse-web directory:
```bash
cd pulse-web
```

2. Install dependencies:
```bash
npm install
```

## Running the Application

1. **Start the PULSE Core backend first** (in a separate terminal):
```bash
cd ../pulse-core
cargo run
```

2. **Start the Next.js development server**:
```bash
npm run dev
```

3. **Open your browser**:
```
http://localhost:3000
```

## How It Works

### Architecture

The dashboard is a client-side React application that polls the PULSE Core API for real-time metrics. It uses Next.js App Router for routing and server-side rendering capabilities.

### Component Structure

```
app/
├── layout.tsx      # Root layout with global styles and effects
├── page.tsx        # Main dashboard page with all components
└── globals.css     # Typewriter theme styles (black/white, scanlines, cursor)
```

### Data Flow

1. **Polling**: The dashboard uses `useEffect` to set up an interval that fetches data from `http://localhost:8080/status` every 500ms

2. **State Management**: React hooks (`useState`) manage:
   - Current network status data
   - Historical block gap data for charts
   - Error states

3. **Data Processing**: 
   - Block gap history is maintained in a rolling window (last 50 data points)
   - Each data point includes timestamp and block gap value
   - Old data points are automatically removed to maintain the window

4. **Visualization**: 
   - Recharts library renders the latency trend graph
   - Real-time updates without page refresh
   - Smooth transitions between data points

### Navigation Sections

The dashboard uses a sidebar navigation with the following sections:

- **Overview**: Network status, AI predictions, metrics (block gap, registry size, gap velocity), block heights, and controls
- **Charts**: Live registry size visualization over time
- **Agents**: Agent Execution Gateway - register agents, view queue status, submit transactions
- **Integration**: API documentation and code examples

### Key Components

#### Overview Section
- **Network Status Card**: Displays current status (GO/STOP/WARNING) with color coding (green/yellow/red)
- **AI Prediction Card**: Predicted gap, congestion probability, and AI recommendation with color coding
- **Metrics Grid**: Block Gap, Registry Size, and Gap Velocity with visual indicators
- **Block Heights**: Proposed vs Executed blocks
- **Controls**: Chaos Mode toggle and Network info

#### Charts Section
- **Live Registry Size Chart**: Line chart showing registry size over time
- 50-second rolling window
- Updates in real-time as new data arrives

#### Agents Section (Agent Execution Gateway)
- **Agent Registration Form**: Register new agents with ID, name, and priority
- **Agent List**: View all registered agents with queue statistics
- **Transaction Submission**: Submit test transactions for registered agents
- **Queue Status**: Real-time queue size and AI recommendation display

#### Integration Section
- **API Documentation**: Complete endpoint reference
- **Code Examples**: Python and JavaScript integration snippets
- **Agent Gateway Endpoints**: Documentation for agent registration and execution APIs

#### Chaos Mode Toggle
- Button to enable/disable artificial latency injection
- Calls `POST /simulate` endpoint on the backend
- Visual feedback when active

### API Integration

The dashboard communicates with the PULSE Core backend via REST API:

**GET /status**
```json
{
  "status": "GO" | "STOP" | "WARNING",
  "block_gap": 1,
  "registry_size": 5,
  "gap_velocity": 0.2,
  "network_pulse": "STABLE",
  "last_proposed_block": 10050,
  "last_executed_block": 10049,
  "is_chaos_mode": false,
  "network": "devnet",
  "predicted_block_gap": 4,
  "congestion_probability": 0.15,
  "ai_recommendation": "EXECUTE",
  "lag_ms": 0
}
```

**Core Metrics:**
- `block_gap`: Difference between proposed and executed blocks (primary congestion indicator)
- `registry_size`: Number of unmatched shard blocks waiting for notarization
- `gap_velocity`: Rate of change of block gap in blocks/second

**AI Fields:**
- `predicted_block_gap`: AI-predicted block gap 15 seconds into the future
- `congestion_probability`: 0.0-1.0 probability of network congestion
- `ai_recommendation`: AI recommendation: `"EXECUTE"`, `"WAIT"`, or `"PAUSE"`

**POST /simulate**
- Toggles chaos mode on/off
- Returns updated status with `is_chaos_mode` flag

**Agent Execution Gateway Endpoints:**

**POST /agents/register**
- Register a new agent
- Request body: `{ "id": string, "name": string, "priority": number (1-10) }`

**POST /agents/:id/execute**
- Submit a transaction for execution
- Request body: `{ "transaction_data": string, "priority": number (optional) }`

**GET /agents/:id/queue**
- Get queue status for a specific agent
- Returns queue size, position, and AI recommendation

**GET /agents**
- List all registered agents
- Returns agent list with queue statistics

### Styling & Theme

The dashboard uses a "Kernel Panic" aesthetic:

- **Colors**: Pure black background (#000000) with white text (#ffffff)
- **Font**: Monospace (Courier New) for typewriter feel
- **Effects**: 
  - Blinking cursor animation
  - Scanline overlay effect
  - CRT flicker animation
- **Layout**: Clean borders, minimal design, terminal-inspired

### Error Handling

- Connection errors are displayed as "OFFLINE" status
- Graceful degradation when backend is unavailable
- Loading state shown during initialization

## Development

### Project Structure

```
pulse-web/
├── app/
│   ├── layout.tsx       # Root layout component
│   ├── page.tsx         # Main dashboard page
│   └── globals.css      # Global styles and animations
├── package.json         # Dependencies and scripts
├── tsconfig.json        # TypeScript configuration
├── tailwind.config.js   # Tailwind CSS configuration
├── next.config.js       # Next.js configuration
└── README.md           # This file
```

### Available Scripts

- `npm run dev` - Start development server
- `npm run build` - Build for production
- `npm start` - Start production server
- `npm run lint` - Run ESLint

### Customization

**Change Polling Interval**: Edit `page.tsx` and modify the interval in `useEffect`:
```typescript
const interval = setInterval(async () => {
  // ... fetch logic
}, 500); // Change 500 to desired milliseconds
```

**Modify Chart Window**: Change the history length in `page.tsx`:
```typescript
if (newHistory.length > 50) newHistory.shift(); // Change 50 to desired count
```

**Update API Endpoint**: Modify the fetch URL in `page.tsx`:
```typescript
const res = await fetch("http://localhost:8080/status");
```

## Troubleshooting

**Dashboard shows "OFFLINE"**
- Ensure PULSE Core backend is running on port 8080
- Check that CORS is enabled in the backend
- Verify network connectivity

**Chart not updating**
- Check browser console for errors
- Verify backend is returning valid JSON
- Ensure polling interval is active

**Styling issues**
- Clear `.next` cache: `rm -rf .next`
- Reinstall dependencies: `rm -rf node_modules && npm install`

## Integration Example

The dashboard is designed to work alongside autonomous agents. Here's a quick integration:

```python
import requests

def check_pulse():
    """Check network status before executing trades"""
    try:
        status = requests.get("http://localhost:8080/status").json()
        if status['status'] == "STOP":
            raise Exception(f"Network Congested! Block Gap: {status['block_gap']} blocks, Registry: {status['registry_size']} unmatched")
        return status
    except Exception as e:
        print(f"PULSE check failed: {e}")
        # Decide whether to proceed or halt

# In your trading loop:
check_pulse()
execute_trade()
```

## License

MIT

## Related

- [PULSE Core](../pulse-core/) - Rust backend service
- [Main README](../README.md) - Project overview
- [Specification](../spec.md) - Technical specification