-- SurgeShield Atomic Redis Token Bucket Rate Limiting Script
local key = KEYS[1]
local capacity = tonumber(ARGV[1])
local refill_rate = tonumber(ARGV[2])
local cost = tonumber(ARGV[3])
local now = tonumber(ARGV[4])

local data = redis.call("HMGET", key, "tokens", "last_refill")
local tokens = tonumber(data[1])
local last_refill = tonumber(data[2])

if tokens == nil then
    tokens = capacity
    last_refill = now
else
    local elapsed = math.max(0, now - last_refill)
    tokens = math.min(capacity, tokens + elapsed * refill_rate)
end

local allowed = 0
local remaining = tokens
local reset_after = 0

if tokens >= cost then
    allowed = 1
    tokens = tokens - cost
    remaining = math.floor(tokens)
    last_refill = now
    redis.call("HMSET", key, "tokens", tokens, "last_refill", last_refill)
    local ttl = math.ceil(capacity / math.max(0.1, refill_rate))
    redis.call("EXPIRE", key, math.max(60, ttl))
else
    local needed = cost - tokens
    reset_after = math.ceil(needed / math.max(0.1, refill_rate))
end

return { allowed, math.floor(remaining), reset_after }
