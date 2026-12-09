import init, * as core from "./vendor/ferrite-core/core.js";
import { METADATA_FORMAT, isStableMonkeyRelease, sha256Hex, validateReleaseMetadata } from "./flasher-utils.mjs";

const OWNER = "DXJungle-Dev-Monkey";
const REPO = "Monkey-Talkie-950-Pro";
const API = `https://api.github.com/repos/${OWNER}/${REPO}`;
const CLIENT = "DX Jungle Monkey Talkie";
const $ = (id) => document.getElementById(id);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const ui = {
  releaseState: $("release-state"), releaseSelect: $("release-select"), monkey: $("monkey-version"), ferrite: $("ferrite-version"),
  date: $("release-date"), sha: $("firmware-sha"), notes: $("release-notes"), firmwareMessage: $("firmware-message"),
  file: $("firmware-file"), localNote: $("local-file-note"), connection: $("connection-state"), radioInfo: $("radio-info"),
  connect: $("connect-radio"), disconnect: $("disconnect-radio"), battery: $("battery-text"), batteryConfirm: $("battery-confirm"),
  flash: $("flash-button"), flashStatus: $("flash-status"), bar: $("progress-bar"), barFill: $("progress-bar").firstElementChild,
  progressText: $("progress-text"), refresh: $("refresh-releases"),
};

let wasm;
let P;
let releaseRows = [];
let selectedFirmware = null;
let selectedRelease = null;
let radio = null;
let flashBusy = false;

function setStatus(el, text, kind = "") {
  el.textContent = text;
  el.className = `status${kind ? ` ${kind}` : ""}`;
}

function pill(el, text, kind = "") {
  el.textContent = text;
  el.className = `pill${kind ? ` ${kind}` : ""}`;
}

function progress(done, total, message) {
  const pct = total ? Math.max(0, Math.min(100, Math.floor(done * 100 / total))) : 0;
  ui.bar.setAttribute("aria-valuenow", String(pct));
  ui.barFill.style.width = `${pct}%`;
  ui.progressText.textContent = `${pct}% · ${message}`;
}

function versionCompare(a, b) {
  const left = String(a).replace(/^v/i, "").split(".").map(Number);
  const right = String(b).replace(/^v/i, "").split(".").map(Number);
  if (left.length !== 3 || right.length !== 3 || [...left, ...right].some((n) => !Number.isSafeInteger(n))) return 0;
  for (let i = 0; i < 3; i++) if (left[i] !== right[i]) return left[i] < right[i] ? -1 : 1;
  return 0;
}

async function jsonResponse(url) {
  const response = await fetch(url, { cache: "no-store", headers: { Accept: "application/vnd.github+json" } });
  if (!response.ok) throw new Error(`GitHub returned ${response.status} for ${url}.`);
  return response.json();
}

function usableRelease(r) {
  return isStableMonkeyRelease(r) && Array.isArray(r.assets) && r.assets.some((a) => a.name === "release-metadata.json");
}

function usableTestBuild(candidate) {
  const meta = candidate?.metadata;
  const asset = candidate?.firmware;
  const digest = String(asset?.digest || "").replace(/^sha256:/i, "").toLowerCase();
  return candidate?.kind === "test" &&
    meta?.format === METADATA_FORMAT &&
    /^\\d+\\.\\d+\\.\\d+$/.test(meta?.monkey_talkie_version || "") &&
    /^\\d+\\.\\d+\\.\\d+$/.test(meta?.ferrite_base_version || "") &&
    /^[0-9a-f]{40}$/i.test(meta?.commit || "") &&
    meta?.firmware?.signed === false &&
    asset?.name === meta?.firmware?.file &&
    /^[0-9a-f]{64}$/.test(meta?.firmware?.sha256 || "") &&
    digest === meta.firmware.sha256.toLowerCase() &&
    typeof asset?.url === "string";
}

async function loadReleases() {
  pill(ui.releaseState, "Checking GitHub…");
  ui.releaseSelect.disabled = true;
  try {
    const catalog = await jsonResponse("./releases/latest.json");
    const stableEntries = Array.isArray(catalog?.releases) ? catalog.releases : [catalog];
    const stableRows = [];
    for (const entry of stableEntries) {
      const release = entry?.release || entry;
      const metadataUrl = entry?.metadata_url || catalog?.metadata_url;
      const metadataSha256 = entry?.metadata_sha256 || catalog?.metadata_sha256;
      const firmwareAsset = entry?.firmware || catalog?.firmware;
      if (!usableRelease(release) || !metadataUrl || !metadataSha256 || !firmwareAsset?.url || !firmwareAsset?.digest) {
        throw new Error("The packaged stable release catalogue is invalid.");
      }
      const metadataResponse = await fetch(metadataUrl, { cache: "no-store" });
      if (!metadataResponse.ok) throw new Error(`Release metadata download failed (${metadataResponse.status}).`);
      const metadataBytes = new Uint8Array(await metadataResponse.arrayBuffer());
      const metadataSha = await sha256Hex(metadataBytes);
      if (metadataSha !== metadataSha256.replace(/^sha256:/i, "").toLowerCase()) {
        throw new Error("The packaged stable release metadata failed its SHA-256 integrity check.");
      }
      const meta = JSON.parse(new TextDecoder().decode(metadataBytes));
      validateReleaseMetadata(release, meta, { name: firmwareAsset.name, digest: firmwareAsset.digest });
      stableRows.push({ ...release, kind: "stable", metadata: meta, firmware: firmwareAsset });
    }
    if (!stableRows.length) throw new Error("No verified stable Monkey Talkie release is available.");

    let testBuild = null;
    const testResponse = await fetch("./releases/test-build.json", { cache: "no-store" });
    if (testResponse.ok) {
      const candidate = await testResponse.json();
      if (usableTestBuild(candidate)) testBuild = candidate;
      else console.warn("The packaged test build catalogue is invalid; ignoring it.");
    } else if (testResponse.status !== 404) {
      throw new Error(`Test build catalogue lookup failed (${testResponse.status}).`);
    }

    releaseRows = [...(testBuild ? [testBuild] : []), ...stableRows].map((r) => ({
      ...r,
      key: `${r.kind === "test" ? "test" : "stable"}:${r.tag_name}`,
    }));
    ui.releaseSelect.replaceChildren();
    releaseRows.forEach((r) => {
      const date = r.published_at ? new Date(r.published_at).toLocaleDateString() : "—";
      const label = r.kind === "test" ? `TESTBUILD · ${r.name} · ${date}` : `${r.name || r.tag_name} · ${date}`;
      ui.releaseSelect.add(new Option(label, r.key));
    });
    ui.releaseSelect.disabled = false;
    pill(ui.releaseState, testBuild ? "Test + stable builds ready" : "Stable releases ready", "ok");
    await chooseRelease(releaseRows[0].key);
  } catch (e) {
    ui.releaseSelect.replaceChildren(new Option("Release lookup unavailable", ""));
    pill(ui.releaseState, "Offline / unavailable", "error");
    setStatus(ui.firmwareMessage, `${e.message} The firmware will not be enabled without verified release data.`, "error");
  }
}

async function getVerifiedMetadata(release) {
  if (release?.kind === "test") {
    if (!usableTestBuild(release)) throw new Error("This test build is incomplete or its metadata does not match.");
    return { meta: release.metadata, firmwareAsset: release.firmware };
  }
  if (!usableRelease(release)) throw new Error("This is not a published stable Monkey Talkie release.");
  const { metadata: meta, firmware: firmwareAsset } = release;
  validateReleaseMetadata(release, meta, { name: firmwareAsset?.name, digest: firmwareAsset?.digest });
  return { meta, firmwareAsset };
}

async function chooseRelease(key) {
  if (selectedFirmware?.source === "local") selectedFirmware.checked.ffw.free();
  selectedFirmware = null;
  selectedRelease = releaseRows.find((r) => r.key === key) || null;
  updateFlashButton();
  if (!selectedRelease) return;
  try {
    const isTest = selectedRelease.kind === "test";
    setStatus(ui.firmwareMessage, isTest ? "Verifying the unsigned test build metadata…" : "Verifying the published release metadata…");
    const { meta, firmwareAsset } = await getVerifiedMetadata(selectedRelease);
    ui.monkey.textContent = `v${meta.monkey_talkie_version}${isTest ? " · TEST" : ""}`;
    ui.ferrite.textContent = `v${meta.ferrite_base_version}`;
    ui.date.textContent = selectedRelease.published_at ? new Date(selectedRelease.published_at).toLocaleString() : "—";
    ui.sha.textContent = meta.firmware.sha256;
    ui.notes.textContent = selectedRelease.body || "No release notes were provided.";
    setStatus(ui.firmwareMessage, isTest
      ? "Test build metadata verified. It is unsigned; SHA-256 and FFW checks run before flashing."
      : "Release metadata verified. Download and firmware checks will run before flashing.", "ok");
    selectedFirmware = { source: "release", meta, asset: firmwareAsset, release: selectedRelease };
  } catch (e) {
    ui.monkey.textContent = ui.ferrite.textContent = ui.date.textContent = ui.sha.textContent = "—";
    ui.notes.textContent = selectedRelease.body || "No release notes were provided.";
    setStatus(ui.firmwareMessage, e.message, "error");
  }
  updateFlashButton();
}

async function prepareFfw(bytes, name, releaseInfo = null) {
  const sha = await sha256Hex(bytes);
  if (releaseInfo && sha.toLowerCase() !== releaseInfo.meta.firmware.sha256.toLowerCase()) {
    throw new Error("The .ffw SHA-256 does not match the published release metadata.");
  }
  let ffw;
  try {
    // The pinned Ferrite core verifies the ZIP manifest, all internal SHA-256 hashes, model/layout and safe SPI ranges.
    // Official Monkey releases are unsigned at present; a release's GitHub digest is verified before this developer-mode parse.
    ffw = new wasm.FfwFile(bytes, true);
  } catch (e) {
    throw new Error(`FFW validation failed: ${e.message}`);
  }
  try {
    const summary = JSON.parse(ffw.summary());
    const imageCheck = JSON.parse(wasm.firmware_check(ffw.btf()));
    if (imageCheck.problems?.length) throw new Error(imageCheck.problems.join("; "));
    if (releaseInfo && summary.version !== releaseInfo.meta.ferrite_base_version) {
      throw new Error(`FFW Ferrite version ${summary.version} does not match release metadata v${releaseInfo.meta.ferrite_base_version}.`);
    }
    return { ffw, summary, name, sha, releaseInfo };
  } catch (e) {
    ffw.free();
    throw e;
  }
}

async function fetchFirmware(candidate) {
  const response = await fetch(candidate.asset.url, { cache: "no-store" });
  if (!response.ok) throw new Error(`Firmware download failed (${response.status}).`);
  const bytes = new Uint8Array(await response.arrayBuffer());
  return prepareFfw(bytes, candidate.asset.name, candidate);
}

function updateFlashButton() {
  ui.flash.disabled = flashBusy || !selectedFirmware || !radio || !radio.compatible || !radio.firmware ||
    (radio.batteryPct !== null && radio.batteryPct < 30) || (radio.batteryPct !== null && radio.batteryPct < 50 && !ui.batteryConfirm.checked) ||
    (radio.batteryPct === null && !ui.batteryConfirm.checked);
}

class WebSerialTransport {
  constructor(port) {
    this.port = port;
    this.onData = () => {};
    this.alive = true;
    this.writeQueue = Promise.resolve();
    this.reader = null;
    this.readTask = this.readLoop();
    port.addEventListener("disconnect", () => { this.alive = false; this.reader?.cancel().catch(() => {}); });
  }
  async readLoop() {
    try {
      while (this.alive && this.port.readable) {
        const reader = this.port.readable.getReader();
        this.reader = reader;
        try {
          while (true) {
            const { value, done } = await reader.read();
            if (done) break;
            if (value?.length) this.onData(value);
          }
        } finally { this.reader = null; reader.releaseLock(); }
      }
    } catch (e) {
      if (this.alive) { this.alive = false; ui.radioInfo.textContent = `USB read stopped: ${e.message}`; }
    }
  }
  write(bytes) {
    this.writeQueue = this.writeQueue.then(async () => {
      if (!this.alive || !this.port.writable) throw new Error("The USB cable disconnected.");
      const writer = this.port.writable.getWriter();
      try { await writer.write(bytes); } finally { writer.releaseLock(); }
    });
    return this.writeQueue;
  }
  async close() {
    this.alive = false;
    try { await this.reader?.cancel(); } catch { /* already stopped */ }
    try { await this.readTask; } catch { /* disconnect */ }
    try { await this.port.close(); } catch { /* already disconnected */ }
  }
}

class RadioLink {
  constructor(transport) {
    this.t = transport;
    this.session = new wasm.Session();
    this.waiters = new Map();
    this.t.onData = (bytes) => {
      for (const answer of JSON.parse(this.session.feed(bytes))) {
        if (answer.event) continue;
        const waiter = this.waiters.get(answer.seq);
        if (!waiter || answer.ty !== (waiter.ty | 0x80)) continue;
        this.waiters.delete(answer.seq);
        clearTimeout(waiter.timer);
        waiter.resolve({ status: answer.status, rest: new Uint8Array(answer.rest) });
      }
    };
  }
  async open() {
    await this.t.write(wasm.Session.opening());
    await sleep(P.timing.open_settle_ms);
    this.session.discard();
    await this.t.write(this.session.take_cable(performance.now()));
  }
  async request(ty, payload = new Uint8Array(), timeout = 4000) {
    if (!this.t.alive) throw new Error("The USB cable disconnected.");
    const seq = this.session.next_seq();
    const answer = new Promise((resolve, reject) => {
      const timer = setTimeout(() => { this.waiters.delete(seq); reject(new Error(`No reply to command 0x${ty.toString(16)}.`)); }, timeout);
      this.waiters.set(seq, { ty, resolve, reject, timer });
    });
    try {
      await this.t.write(this.session.request(ty, payload, performance.now()));
      const result = await answer;
      if (result.status !== 0) throw new Error(wasm.status_text(result.status, result.rest));
      return result.rest;
    } catch (e) {
      const waiter = this.waiters.get(seq);
      if (waiter) clearTimeout(waiter.timer);
      this.waiters.delete(seq);
      throw e;
    }
  }
  async identify() {
    const h = JSON.parse(wasm.parse_hello(await this.request(P.msg.HELLO, wasm.hello_payload_lz(CLIENT, false))));
    if (!h || h.protocol !== P.protocol) throw new Error("This radio speaks an unsupported firmware link protocol.");
    const info = JSON.parse(wasm.parse_info(await this.request(P.msg.INFO)));
    if (!info) throw new Error("The radio model/version information could not be read.");
    return { hello: h, info };
  }
  async battery() {
    try {
      const state = JSON.parse(wasm.state_parse(await this.request(P.msg.STATE, new Uint8Array(), 3500)));
      const value = Number(state?.battery_pct);
      return Number.isFinite(value) && value >= 0 && value <= 100 ? value : null;
    } catch { return null; }
  }
  close() {
    for (const waiter of this.waiters.values()) { clearTimeout(waiter.timer); waiter.reject(new Error("Radio link closed.")); }
    this.waiters.clear();
    try { this.session.free(); } catch { /* wasm glue version */ }
  }
}

async function connectRadio() {
  if (!navigator.serial) throw new Error("Web Serial is unavailable. Use desktop Chrome or Edge over HTTPS.");
  const port = await navigator.serial.requestPort({ filters: [0x1a86, 0x10c4, 0x0403, 0x067b].map((usbVendorId) => ({ usbVendorId })) });
  await port.open({ baudRate: 115200, dataBits: 8, stopBits: 1, parity: "none", bufferSize: 65536 });
  const transport = new WebSerialTransport(port);
  const link = new RadioLink(transport);
  try {
    await link.open();
    const detected = await link.identify();
    const batteryPct = await link.battery();
    radio = { transport, link, compatible: true, firmware: detected.info.firmware, build: detected.info.build?.name || "", layouts: detected.hello.layouts, batteryPct };
    pill(ui.connection, "Ferrite radio detected", "ok");
    ui.radioInfo.textContent = `Firmware ${radio.firmware} · build ${radio.build || "unknown"} · link protocol ${detected.hello.protocol}. RT-950 platform model is checked against the selected FFW before writing.`;
    ui.battery.textContent = batteryPct === null ? "Battery: not readable; charge the radio and confirm below." : `Battery: ${Math.round(batteryPct)}%`;
    ui.connect.disabled = true;
    ui.disconnect.disabled = false;
    updateFlashButton();
  } catch (e) {
    link.close();
    await transport.close();
    throw e;
  }
}

async function disconnectRadio() {
  if (flashBusy) return;
  if (radio) {
    radio.link.close();
    await radio.transport.close();
  }
  radio = null;
  pill(ui.connection, "Not connected");
  ui.radioInfo.textContent = "No radio detected.";
  ui.battery.textContent = "Battery: connect the radio to check.";
  ui.connect.disabled = false;
  ui.disconnect.disabled = true;
  updateFlashButton();
}

function waitBoot(reader, transport, command, timeoutMs) {
  const until = performance.now() + timeoutMs;
  return new Promise((resolve) => {
    const poll = () => {
      for (let i = 0; i + 1 < bootReplies.length; i += 2) {
        if (bootReplies[i] === command) {
          const result = bootReplies[i + 1];
          bootReplies.splice(i, 2);
          resolve(result);
          return;
        }
      }
      if (!transport.alive || performance.now() >= until) { resolve(null); return; }
      setTimeout(poll, 5);
    };
    poll();
  });
}

let bootReplies = [];
function enterBootReader(transport) {
  const reader = new wasm.BootReader();
  bootReplies = [];
  transport.onData = (bytes) => {
    const pairs = reader.feed(bytes);
    for (const b of pairs) bootReplies.push(b);
  };
  return reader;
}

async function probeBoot(reader, transport, maxMs) {
  const probe = wasm.boot_probe();
  const end = performance.now() + maxMs;
  while (performance.now() < end) {
    await transport.write(probe);
    const answer = await waitBoot(reader, transport, 0x42, 50);
    if (answer !== null) { await sleep(100); return answer; }
  }
  return null;
}

async function sendBootCommand(reader, transport, update, i) {
  const step = JSON.parse(update.step(i));
  let lostReply = false;
  for (let attempt = 0; attempt < 3; attempt++) {
    reader.clear();
    bootReplies = [];
    await transport.write(update.frame(i));
    const answer = await waitBoot(reader, transport, step.cmd, step.timeout_ms);
    if (answer === 0x06) return answer;
    if (answer === 0xe2 && lostReply && step.block !== null) return 0x06;
    if (answer === null || answer === 0xe1) { lostReply = answer === null; continue; }
    if (step.what === "end") return 0x06;
    throw new Error(`${step.what}: ${answer === null ? "no bootloader reply" : wasm.boot_result_text(answer)}. The radio may remain in its bootloader; leave it powered and retry/resume using Ferrite Console.`);
  }
  if (step.what === "end") return 0x06;
  throw new Error(`${step.what}: no reply after three attempts. Leave the radio powered and cable connected; resume the update with Ferrite Console.`);
}

async function reconnectAfterMcu(transport) {
  await sleep(1700);
  const deadline = performance.now() + 40000;
  let lastError;
  while (performance.now() < deadline && transport.alive) {
    const link = new RadioLink(transport);
    try {
      await link.open();
      const found = await link.identify();
      return { link, found };
    } catch (e) {
      lastError = e;
      link.close();
      await sleep(900);
    }
  }
  throw new Error(`The new firmware did not reconnect. ${lastError?.message || "Check the radio screen."} Keep it powered and use Ferrite Console's recovery/update flow.`);
}

async function writeParts(transport, link, ffw, baseDone, baseTotal) {
  const count = ffw.len();
  for (let i = 0; i < count; i++) {
    const kind = ffw.kind(i);
    progress(baseDone + i, baseTotal, kind === "stamp" ? "Finalising firmware data" : `Writing ${ffw.region(i).replace(/^spi\//, "")}`);
    const payload = ffw.payload(i);
    try {
      const reply = await link.request(ffw.msg(i), payload, kind === "crc" ? 20000 : 6000);
      if (kind === "crc") {
        const got = new DataView(reply.buffer, reply.byteOffset, reply.byteLength).getUint32(0, true);
        const expected = ffw.expect(i) >>> 0;
        if (got !== expected) throw new Error(`${ffw.region(i)} read-back CRC differs. The firmware should still run; reconnect and retry the same update.`);
      }
    } catch (e) {
      if (kind !== "stamp") throw e;
      // The final layout stamp immediately restarts the radio; the acknowledgement can be lost during that restart.
    }
  }
  link.close();
  return reconnectAfterMcu(transport);
}

async function flashSelected() {
  if (!navigator.locks?.request) {
    setStatus(ui.flashStatus, "This browser cannot lock firmware updates across tabs. Update Chrome or Edge and retry.", "error");
    return;
  }
  await navigator.locks.request("dxjungle-monkey-talkie-firmware-flash", { mode: "exclusive", ifAvailable: true }, async (lock) => {
    if (!lock) {
      setStatus(ui.flashStatus, "Another Monkey Talkie flash is already running in a browser tab. Wait for it to finish.", "error");
      return;
    }
    await flashSelectedLocked();
  });
}

async function flashSelectedLocked() {
  if (flashBusy || !selectedFirmware || !radio) return;
  const chosen = selectedFirmware;
  if (radio.batteryPct !== null && radio.batteryPct < 30) return setStatus(ui.flashStatus, "Battery is below 30%. Charge the radio before flashing.", "error");
  if ((radio.batteryPct === null || radio.batteryPct < 50) && !ui.batteryConfirm.checked) {
    return setStatus(ui.flashStatus, "Charge the radio or confirm that it is charged before continuing.", "error");
  }
  if (!confirm(`Install ${chosen.displayName || chosen.asset?.name || chosen.name}? Keep the radio powered and connected until the update completes.`)) return;
  flashBusy = true;
  updateFlashButton();
  ui.releaseSelect.disabled = ui.file.disabled = true;
  ui.connect.disabled = ui.disconnect.disabled = true;
  let fw, radioLink = radio.link;
  try {
    setStatus(ui.flashStatus, "Downloading and validating the selected firmware…");
    if (chosen.source === "release") fw = await fetchFirmware(chosen);
    else fw = chosen.checked;
    if (!fw) throw new Error("No validated firmware file is selected.");
    const current = radio.firmware.replace(/^v/, "");
    if (versionCompare(fw.summary.version, current) < 0) {
      if (!confirm(`This is a downgrade from Ferrite ${radio.firmware} to ${fw.summary.version}. Continue only if you intend to downgrade.`)) return;
    }
    if (!radio.layouts || radio.layouts.chip !== fw.summary.layout || radio.layouts.firmware !== fw.summary.layout) {
      throw new Error(`The radio data layout (${radio.layouts ? `${radio.layouts.chip}/${radio.layouts.firmware}` : "unknown"}) does not match the FFW layout ${fw.summary.layout}. Use Ferrite Console for a layout migration.`);
    }
    const info = await radioLink.request(P.msg.INFO);
    if (!info.length) throw new Error("Radio identification was lost. Reconnect before writing.");

    setStatus(ui.flashStatus, "Requesting a controlled restart into the stock bootloader…");
    try { await radioLink.request(P.msg.REBOOT, new Uint8Array(), 2500); }
    catch (e) {
      if (!/^No reply to command/.test(e.message)) throw e;
      // The radio may restart before its reply reaches the browser. The bootloader probe decides.
    }
    radioLink.close();
    const reader = enterBootReader(radio.transport);
    const boot = await probeBoot(reader, radio.transport, 30000);
    if (boot === null) throw new Error("No bootloader answer within 30 seconds. Leave the radio powered, reconnect the cable, and use Ferrite Console to recover.");
    if (boot !== 0x06 && boot !== 0xe5) throw new Error(`Unexpected bootloader response 0x${boot.toString(16)}. Stop and use Ferrite Console recovery.`);

    const image = fw.ffw.btf();
    const update = new wasm.FirmwareUpdate(image);
    const blocks = update.blocks();
    const steps = update.steps();
    const partCount = fw.ffw.len();
    setStatus(ui.flashStatus, `Validated ${fw.summary.version}; writing the firmware image. Do not disconnect.`);
    for (let i = 0; i < steps; i++) {
      const step = JSON.parse(update.step(i));
      await sendBootCommand(reader, radio.transport, update, i);
      if (step.block !== null) progress(step.block + 1, blocks + partCount, `Firmware block ${step.block + 1} of ${blocks}`);
      else progress(i < 3 ? 0 : blocks, blocks + partCount, `Bootloader: ${step.what}`);
    }
    update.free();
    setStatus(ui.flashStatus, "Firmware image written. Waiting for the radio to restart…");
    let active = await reconnectAfterMcu(radio.transport);
    if (active.found.hello.layouts && active.found.hello.layouts.firmware !== active.found.hello.layouts.chip) {
      active.link.close();
      throw new Error("The firmware needs a data-layout migration. Stop here and open Ferrite Console to finish the update safely.");
    }
    setStatus(ui.flashStatus, "Firmware restarted. Writing and checking the validated SPI data files…");
    if (partCount) {
      active = await writeParts(radio.transport, active.link, fw.ffw, blocks, blocks + partCount);
    } else active.link.close();
    radio.link = active.link;
    radio.firmware = active.found.info.firmware;
    radio.build = active.found.info.build?.name || "";
    radio.layouts = active.found.hello.layouts;
    pill(ui.connection, "Update complete", "ok");
    ui.radioInfo.textContent = `Firmware ${radio.firmware} · build ${radio.build || "unknown"}. The radio answered after the update.`;
    progress(blocks + partCount, blocks + partCount, "Update complete");
    setStatus(ui.flashStatus, "Firmware update completed and the radio reconnected.", "ok");
  } catch (e) {
    setStatus(ui.flashStatus, e.message, "error");
    pill(ui.connection, radio?.transport?.alive ? "Check radio state" : "USB disconnected", "error");
  } finally {
    if (fw?.ffw && chosen.source === "release") fw.ffw.free();
    flashBusy = false;
    ui.releaseSelect.disabled = !releaseRows.length;
    ui.file.disabled = false;
    ui.connect.disabled = !!radio;
    ui.disconnect.disabled = !radio;
    updateFlashButton();
  }
}

ui.releaseSelect.addEventListener("change", () => chooseRelease(ui.releaseSelect.value));
ui.refresh.addEventListener("click", loadReleases);
ui.connect.addEventListener("click", async () => {
  ui.connect.disabled = true;
  try { await connectRadio(); }
  catch (e) { pill(ui.connection, "Connection failed", "error"); ui.radioInfo.textContent = e.message; ui.connect.disabled = false; }
});
ui.disconnect.addEventListener("click", disconnectRadio);
ui.batteryConfirm.addEventListener("change", updateFlashButton);
ui.flash.addEventListener("click", flashSelected);
ui.file.addEventListener("change", async () => {
  const file = ui.file.files?.[0];
  if (!file) return;
  if (!/\.ffw$/i.test(file.name)) { setStatus(ui.firmwareMessage, "Choose a .ffw update file.", "error"); return; }
  try {
    const checked = await prepareFfw(new Uint8Array(await file.arrayBuffer()), file.name);
    if (selectedFirmware?.source === "local") selectedFirmware.checked.ffw.free();
    selectedRelease = null;
    selectedFirmware = { source: "local", name: file.name, displayName: file.name, checked };
    ui.monkey.textContent = file.name.match(/-v(\d+\.\d+\.\d+)-Ferrite-/i)?.[1] ? `v${file.name.match(/-v(\d+\.\d+\.\d+)-Ferrite-/i)[1]}` : "local file";
    ui.ferrite.textContent = `v${checked.summary.version}`;
    ui.date.textContent = "Local file";
    ui.sha.textContent = checked.sha;
    ui.notes.textContent = "Local file selected. It has not been authenticated as an official release.";
    ui.localNote.textContent = "Local file was structurally checked, including the RT-950 model, SPI layout, internal hashes and protected memory ranges. This does not authenticate its publisher.";
    setStatus(ui.firmwareMessage, `Validated local FFW: ${file.name}. SHA-256 ${checked.sha}.`, "ok");
  } catch (e) {
    selectedFirmware = null;
    setStatus(ui.firmwareMessage, e.message, "error");
  }
  updateFlashButton();
});

try {
  await init();
  wasm = core;
  P = JSON.parse(wasm.protocol());
  await loadReleases();
} catch (e) {
  pill(ui.releaseState, "Flasher core unavailable", "error");
  setStatus(ui.firmwareMessage, `Couldn't load the pinned Ferrite update core: ${e.message}. Try again after the Pages build completes.`, "error");
}
