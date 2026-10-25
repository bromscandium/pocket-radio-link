local M = {}

local dir = ((debug.getinfo(1, "S").source:match("^@(.*[\\/])") or ".\\") .. "..\\link\\")
local state = { alive = false, connected = false, playing = false, title = "", artist = "", fx = true, strength = 0.85 }
local lastRead = -1
local sentPlay = nil
local sentVolume = -1

local function note(msg)
    print("[PocketRadio] spotify: " .. msg .. "\n")
end

local function alive(o)
    return o ~= nil and o:IsValid()
end

function M.send(cmd)
    local f, err = io.open(dir .. "command.txt", "a")
    if not f then
        note("cannot write command " .. cmd .. ": " .. tostring(err))
        return false
    end
    f:write(cmd .. "\n")
    f:close()
    note("sent " .. cmd)
    return true
end

function M.status()
    if os.clock() - lastRead < 0.5 then return state end
    lastRead = os.clock()
    local f = io.open(dir .. "status.txt", "r")
    if not f then
        state.alive = false
        return state
    end
    local text = f:read("*a") or ""
    f:close()
    local kv = {}
    for k, v in text:gmatch("([%w_]+)=([^\r\n]*)") do kv[k] = v end
    local beat = tonumber(kv.heartbeat) or 0
    state.alive = math.abs(os.time() - beat) <= 5
    state.connected = kv.connected == "1"
    state.playing = kv.playing == "1"
    state.title = kv.title or ""
    state.artist = kv.artist or ""
    if kv.fx then state.fx = kv.fx == "1" end
    state.strength = math.max(0, math.min(1, tonumber(kv.strength) or state.strength))
    state.radio = kv.radio == "1"
    return state
end

function M.setPlaying(on)
    if sentPlay == on or (not on and sentPlay == nil) then return end
    if M.send(on and "play" or "pause") then sentPlay = on end
end

local mainVolume, mainRead = 1, -100

function M.mainVolume()
    if os.clock() - mainRead < 5 then return mainVolume end
    mainRead = os.clock()
    local root = os.getenv("LOCALAPPDATA")
    if not root then return mainVolume end
    for _, name in ipairs({ "AppliedSettingsWin64.cfg", "AppliedSettingsWinGDK.cfg" }) do
        local f = io.open(root .. "\\Stalker2\\Saved\\GameSettings\\" .. name, "r")
        if f then
            local text = f:read("*a") or ""
            f:close()
            local main = tonumber(text:match("MainVolume%s*=%s*([%d%.]+)"))
            if main then
                mainVolume = math.max(0, math.min(1, main / 100))
                return mainVolume
            end
        end
    end
    return mainVolume
end

local statics, kismet = nil, nil
local lastPaused = nil
local slowmo = 0

local function gameplayStatics()
    if not alive(statics) then
        local ok, s = pcall(StaticFindObject, "/Script/Engine.Default__GameplayStatics")
        statics = ok and s or nil
    end
    return statics
end

function M.paused(context)
    local gs = gameplayStatics()
    if not alive(gs) then return false end
    local pc = FindFirstOf("PlayerController")
    local ctx = alive(pc) and pc or context
    if not alive(ctx) then return false end
    local okP, p = pcall(function() return gs:IsGamePaused(ctx) end)
    local okD, dilation = pcall(function() return gs:GetGlobalTimeDilation(ctx) end)
    if okD and type(dilation) == "number" then
        slowmo = math.max(0, math.min(1, 1 - dilation))
    else
        slowmo = 0
    end
    local paused = (okP and p == true) or slowmo > 0.99
    if paused ~= lastPaused then
        lastPaused = paused
        note(string.format("paused=%s (IsGamePaused=%s, dilation=%s)", tostring(paused), tostring(p), tostring(dilation)))
    end
    return paused
end

local eq, dyn, limiter, reverb = nil, nil, nil, nil
local capture, captureOwner, captureClass = nil, nil, nil
local env = { enclosed = 0, roof = false, size = 40, next = 0 }
local applied = {}

local RADIO_EQ = {
    { 35, 1.5, -48 },
    { 70, 1.5, -48 },
    { 140, 1.5, -40 },
    { 260, 1.0, -22 },
    { 1200, 1.0, 6 },
    { 2000, 1.0, 9 },
    { 3600, 1.0, -18 },
    { 6000, 1.5, -42 },
    { 11000, 2.0, -48 },
}

local function construct(path, outer)
    local ok, cls = pcall(StaticFindObject, path)
    if not ok or not alive(cls) then
        note("missing " .. path)
        return nil
    end
    local okO, obj = pcall(StaticConstructObject, cls, outer)
    if okO and alive(obj) then return obj end
    note("could not create " .. path .. ": " .. tostring(obj))
    return nil
end

local function trace(from, to, ignore)
    local hit = {}
    local ok, did = pcall(function()
        return kismet:LineTraceSingle(from, from, to, 0, false, ignore, 0, hit, true,
            { R = 0, G = 0, B = 0, A = 0 }, { R = 0, G = 0, B = 0, A = 0 }, 0.0)
    end)
    if ok and did then
        local okD, d = pcall(function() return hit.Distance end)
        return okD and d or nil
    end
    return nil
end

local function measure(actor)
    if os.clock() < env.next then return end
    env.next = os.clock() + 1.0
    if not alive(kismet) then
        local ok, k = pcall(StaticFindObject, "/Script/Engine.Default__KismetSystemLibrary")
        kismet = ok and k or nil
        if not alive(kismet) then return end
    end
    local okL, loc = pcall(function() return actor:K2_GetActorLocation() end)
    if not okL then return end
    local ignore = { actor }
    pcall(function()
        local parent = actor:GetAttachParentActor()
        if alive(parent) then ignore[2] = parent end
    end)
    local from = { X = loc.X, Y = loc.Y, Z = loc.Z + 60 }
    local reach = 4000
    local up = trace(from, { X = from.X, Y = from.Y, Z = from.Z + reach }, ignore)
    local hits, total = 0, 0
    for i = 0, 11 do
        local a = i * math.pi / 6
        local d = trace(from, { X = from.X + math.cos(a) * reach, Y = from.Y + math.sin(a) * reach, Z = from.Z + 40 }, ignore)
        if d then
            hits = hits + 1
            total = total + d
        end
    end
    local enclosed = hits / 12
    local size = hits > 0 and (total / hits) / 100 or reach / 100
    env.enclosed = env.enclosed + (enclosed - env.enclosed) * 0.5
    env.size = env.size + (size - env.size) * 0.5
    env.roof = up ~= nil and up < 2500
end

local function setEq(gains)
    if not alive(eq) then return end
    pcall(function()
        local s = eq.Settings
        local arr = s.EQBands
        for i, b in ipairs(RADIO_EQ) do
            arr[i] = { Frequency = b[1], Bandwidth = b[2], GainDb = gains[i], bEnabled = true }
            local band = arr[i]
            band.Frequency = b[1]
            band.Bandwidth = b[2]
            band.GainDb = gains[i]
            band.bEnabled = true
        end
        eq:SetSettings(s)
    end)
end

local function applyFx()
    local s = M.status()
    local k = (s.fx and not s.radio) and s.strength or 0
    local inside = env.roof and env.enclosed > 0.5
    local cave = env.roof and env.enclosed > 0.8 and env.size < 15
    local key = string.format("%.2f|%.2f|%.2f|%s|%s|%.1f", k, slowmo, env.enclosed, tostring(inside), tostring(cave), env.size)
    if applied.key == key then return end
    applied.key = key

    local gains = {}
    for i, b in ipairs(RADIO_EQ) do gains[i] = b[3] * k end
    if slowmo > 0.05 then
        for i = 5, #gains do gains[i] = gains[i] - 30 * slowmo end
    end
    setEq(gains)

    local lpf = 20000 - (20000 - 2800) * k
    if inside then lpf = lpf * 0.85 end
    if cave then lpf = lpf * 0.8 end
    lpf = lpf * (1 - 0.85 * slowmo)
    if alive(capture) then
        pcall(function()
            capture:SetLowPassFilterEnabled(lpf < 19000)
            capture:SetLowPassFilterFrequency(math.max(250, lpf))
        end)
    end

    if alive(dyn) then
        pcall(function()
            local d = dyn.Settings
            d.DynamicsProcessorType = 0
            d.LookAheadMsec = 1.0
            d.AttackTimeMsec = 1.0
            d.ReleaseTimeMsec = 60.0
            d.ThresholdDb = -12 - 26 * k
            d.Ratio = 1 + 19 * k
            d.KneeBandwidthDb = 2.0
            d.InputGainDb = 18 * k
            d.OutputGainDb = 6 * k
            d.bAnalogMode = true
            dyn:SetSettings(d)
        end)
    end
    if alive(limiter) then
        pcall(function()
            local d = limiter.Settings
            d.DynamicsProcessorType = 1
            d.LookAheadMsec = 0.0
            d.AttackTimeMsec = 0.1
            d.ReleaseTimeMsec = 8.0
            d.ThresholdDb = -1 - 8 * k
            d.Ratio = 20.0
            d.KneeBandwidthDb = 0.0
            d.InputGainDb = 10 * k
            d.OutputGainDb = -2 * k
            d.bAnalogMode = false
            limiter:SetSettings(d)
        end)
    end

    if alive(reverb) then
        local wet, decay
        if cave then
            wet, decay = 0.45, 2.6
        elseif inside then
            wet = 0.18 + 0.2 * env.enclosed
            decay = math.max(0.4, math.min(2.2, 0.3 + env.size * 0.12))
        elseif env.enclosed > 0.4 then
            wet, decay = 0.12, 0.8
        else
            wet, decay = 0.04, 0.5
        end
        wet = wet + 0.25 * slowmo
        decay = decay + 1.5 * slowmo
        pcall(function()
            local r = reverb.Settings
            r.bBypass = false
            r.Density = 0.7
            r.Diffusion = 0.8
            r.GainHF = 0.5
            r.DecayHFRatio = 0.5
            r.ReflectionsDelay = 0.01
            r.LateDelay = math.min(0.1, 0.01 + decay * 0.02)
            r.DecayTime = decay
            r.WetLevel = wet
            r.DryLevel = 1.0 - 0.3 * slowmo
            reverb:SetSettings(r)
        end)
    end
end

local effectsAdded = false

local function addEffects(context)
    if effectsAdded then return end
    effectsAdded = true
    local okL, lib = pcall(StaticFindObject, "/Script/AudioMixer.Default__AudioMixerBlueprintLibrary")
    if not okL or not alive(lib) then
        note("no AudioMixerBlueprintLibrary, radio effect off")
        return
    end
    local outer = FindFirstOf("GameInstance")
    local function add(name, preset)
        if not preset then return nil end
        local ok, err = pcall(function() lib:AddMasterSubmixEffect(context, preset) end)
        note(name .. (ok and " on" or (" failed: " .. tostring(err))))
        return ok and preset or nil
    end
    eq = add("eq", construct("/Script/AudioMixer.SubmixEffectSubmixEQPreset", outer))
    dyn = add("compressor", construct("/Script/AudioMixer.SubmixEffectDynamicsProcessorPreset", outer))
    limiter = add("limiter", construct("/Script/AudioMixer.SubmixEffectDynamicsProcessorPreset", outer))
    reverb = add("reverb", construct("/Script/AudioMixer.SubmixEffectReverbPreset", outer))
    applied.key = nil
end

function M.startCapture(actor)
    if not alive(actor) then return false end
    addEffects(actor)
    measure(actor)
    if alive(capture) and captureOwner == actor then
        local ok, playing = pcall(function() return capture:IsPlaying() end)
        if not (ok and playing) then pcall(function() capture:Start() end) end
        applyFx()
        return true
    end
    M.stopCapture()
    if not alive(captureClass) then
        local ok, c = pcall(StaticFindObject, "/Script/AudioCapture.AudioCaptureComponent")
        captureClass = ok and c or nil
        if not alive(captureClass) then return false end
    end
    local ok, comp = pcall(function()
        return actor:AddComponentByClass(captureClass, false, {
            Rotation = { X = 0, Y = 0, Z = 0, W = 1 },
            Translation = { X = 0, Y = 0, Z = 0 },
            Scale3D = { X = 1, Y = 1, Z = 1 },
        }, false)
    end)
    if not ok or not alive(comp) then return false end
    capture, captureOwner, sentVolume = comp, actor, -1
    pcall(function() capture:SetVolumeMultiplier(0) end)
    pcall(function() capture:Start() end)
    applied.key = nil
    applyFx()
    note("capture started")
    return true
end

function M.stopCapture()
    if alive(capture) then pcall(function() capture:Stop() end) end
end

function M.setVolume(v)
    v = math.max(0, math.min(1, v * M.mainVolume() * (1 - 0.6 * slowmo)))
    if not alive(capture) or math.abs(v - sentVolume) < 0.005 then return end
    if pcall(function() capture:SetVolumeMultiplier(v) end) then sentVolume = v end
end

function M.ticker()
    local s = M.status()
    if not s.alive then return "SPOTIFY  //  LINK OFFLINE  //  START POCKET RADIO LINK  //  " end
    if not s.connected then return "SPOTIFY  //  WAITING FOR SPOTIFY  //  " end
    if s.title == "" then return "SPOTIFY  //  " end
    local line = "SPOTIFY  //  " .. s.title:upper()
    if s.artist ~= "" then line = line .. "  //  " .. s.artist:upper() end
    return line .. "  //  "
end

return M
