#!/usr/bin/env python3
"""Analisador de logs e telemetria ao vivo do AconteseNvidia v1.1 (motor LARP).

Uso:
    python scripts/analisar-telemetria.py --log G:\\GTA6\\Larp\\logs\\play.log
    python scripts/analisar-telemetria.py --log ... --jsonl ... --multi-ai
    python scripts/analisar-telemetria.py --log ... --jsonl ... --live
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import time
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

ANSI_RE = re.compile(r"\x1b\[[0-9;]*m")
FRAME_RE = re.compile(
    r"^(?P<ts>\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2})\.\d+Z\s+INFO\s+larp_gpu::host:\s+"
    r"(?P<fps>[\d.]+) fps,\s+(?P<frame_ms>[\d.]+) ms/frame\s+"
    r"\((?P<prep_ms>[\d.]+) ms preparing:\s+copies\s+(?P<copy_ms>[\d.]+) ms\s+(?P<copy_mb>[\d.]+) MB;\s+"
    r"(?P<gpu_ms>[\d.]+) ms on the GPU;\s+(?P<back_ms>[\d.]+) ms copying back\s+(?P<back_mb>[\d.]+) MB\),\s+"
    r"(?P<draws>\d+) draws/frame;\s+dropped per frame:\s+(?P<dropped>\d+) without a host pipeline\s+"
    r"\((?P<making>\d+) being made\)"
)
PRESENTS_RE = re.compile(
    r"^(?P<ts>\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2})\.\d+Z\s+INFO\s+larp_gpu::host:\s+"
    r"times between presents over (?P<frames>\d+) frames:\s+"
    r"shortest (?P<shortest>[\d.]+) ms,\s+median (?P<median>[\d.]+),\s+"
    r"95th percentile (?P<p95>[\d.]+),\s+99th (?P<p99>[\d.]+),\s+longest (?P<longest>[\d.]+);"
)
USER_PATH_RE = re.compile(r"(?i)[A-Z]:\\Users\\[^\\/:*?\"<>|\r\n]+")


@dataclass
class FrameSample:
    ts: str
    fps: float
    frame_ms: float
    prep_ms: float
    copy_ms: float
    copy_mb: float
    gpu_ms: float
    back_ms: float
    back_mb: float
    draws: int
    dropped: int
    making: int


@dataclass
class LogSummary:
    total_lines: int = 0
    console: str = ""
    resolution: str = ""
    upscaler: str = ""
    gpu_upload: str = ""
    byte_views: str = ""
    shaders_replaced: int = 0
    pipelines_queued: int = 0
    first_ts: str = ""
    last_ts: str = ""
    device_removed: int = 0
    dred_lines: list[str] = field(default_factory=list)
    regions_errors: int = 0
    error_groups: Counter[str] = field(default_factory=Counter)
    warn_groups: Counter[str] = field(default_factory=Counter)
    samples: list[FrameSample] = field(default_factory=list)
    stutters: list[tuple[str, float, float, int]] = field(default_factory=list)
    clean_exit: bool = False


def strip_ansi(text: str) -> str:
    return ANSI_RE.sub("", text)


def sanitize_text(text: str) -> str:
    return USER_PATH_RE.sub(r"C:\\Users\\<user>", text)


def percentile(sorted_vals: list[float], pct: float) -> float:
    if not sorted_vals:
        return 0.0
    idx = min(len(sorted_vals) - 1, max(0, int(len(sorted_vals) * pct)))
    return sorted_vals[idx]


def summarize_group(vals: list[float]) -> dict[str, float]:
    if not vals:
        return {"min": 0.0, "p10": 0.0, "med": 0.0, "p90": 0.0, "p95": 0.0, "max": 0.0}
    s = sorted(vals)
    return {
        "min": s[0],
        "p10": percentile(s, 0.10),
        "med": percentile(s, 0.50),
        "p90": percentile(s, 0.90),
        "p95": percentile(s, 0.95),
        "max": s[-1],
    }


def parse_play_log(path: Path) -> LogSummary:
    summary = LogSummary()
    if not path.is_file():
        return summary

    with path.open("r", encoding="utf-8", errors="replace") as f:
        for raw_line in f:
            summary.total_lines += 1
            line = strip_ansi(raw_line.rstrip("\r\n"))

            if line.startswith("console "):
                summary.console = line.split(None, 1)[1].strip()
            elif line.startswith("resolution ") and "output size" in line:
                raw_res = line.split(":", 1)[-1].strip()
                summary.resolution = raw_res.split(" from ", 1)[0].strip()
            elif "larp_gpu::shader_replace: shader replacements: folder read" in line:
                m = re.search(r"usable=(\d+)", line)
                if m:
                    summary.shaders_replaced = int(m.group(1))
            elif "pipelines: those of the title's creations in earlier runs are queued" in line:
                m = re.search(r"queued=(\d+)", line)
                if m:
                    summary.pipelines_queued = int(m.group(1))
            elif "card memory the CPU maps" in line:
                m = re.search(r'way="([^"]+)"', line)
                if m:
                    summary.gpu_upload = m.group(1)
            elif "buffer views by byte offset" in line:
                m = re.search(r"supported=(true|false)", line)
                if m:
                    summary.byte_views = m.group(1)
            elif "upscaler: the title made its FidelityFX context" in line:
                m = re.search(r'upscaler="([^"]+)"', line)
                if m:
                    summary.upscaler = m.group(1)
            elif "title: ending (suspended)" in line:
                summary.clean_exit = True

            ts_m = re.match(r"^(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2})\.\d+Z\s+", line)
            if ts_m:
                if not summary.first_ts:
                    summary.first_ts = ts_m.group(1)
                summary.last_ts = ts_m.group(1)

            if "0x887A0005" in line or "device removed" in line.lower():
                summary.device_removed += 1
            if "DRED" in line or "breadcrumb" in line.lower() or "faulting" in line.lower():
                if "no breadcrumbs: device-removed data is off" not in line:
                    summary.dred_lines.append(sanitize_text(line))

            if " ERROR " in line:
                if "larp_gpu::regions:" in line:
                    summary.regions_errors += 1
                key = re.sub(r"\s+at=0x[0-9a-fA-F]+.*", "", line)
                key = re.sub(r"^\S+\s+ERROR\s+", "", key)[:90]
                summary.error_groups[key] += 1
            elif " WARN " in line:
                key = re.sub(r"\s+(at|count|offset|error)=.*", "", line)
                key = re.sub(r"^\S+\s+WARN\s+", "", key)[:90]
                summary.warn_groups[key] += 1

            fm = FRAME_RE.match(line)
            if fm:
                summary.samples.append(
                    FrameSample(
                        ts=fm.group("ts"),
                        fps=float(fm.group("fps")),
                        frame_ms=float(fm.group("frame_ms")),
                        prep_ms=float(fm.group("prep_ms")),
                        copy_ms=float(fm.group("copy_ms")),
                        copy_mb=float(fm.group("copy_mb")),
                        gpu_ms=float(fm.group("gpu_ms")),
                        back_ms=float(fm.group("back_ms")),
                        back_mb=float(fm.group("back_mb")),
                        draws=int(fm.group("draws")),
                        dropped=int(fm.group("dropped")),
                        making=int(fm.group("making")),
                    )
                )
                continue

            pm = PRESENTS_RE.match(line)
            if pm:
                longest = float(pm.group("longest"))
                if longest >= 150.0:
                    summary.stutters.append(
                        (
                            pm.group("ts"),
                            longest,
                            float(pm.group("median")),
                            int(pm.group("frames")),
                        )
                    )

    return summary


def parse_jsonl(path: Path) -> list[dict[str, Any]]:
    records: list[dict[str, Any]] = []
    if not path.is_file():
        return records
    with path.open("r", encoding="utf-8", errors="replace") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            try:
                records.append(json.loads(line))
            except json.JSONDecodeError:
                continue
    return records


def classify_bottlenecks(summary: LogSummary, jsonl_records: list[dict[str, Any]]) -> list[str]:
    findings: list[str] = []
    if summary.device_removed > 0:
        findings.append(
            f"CRÍTICO — Device Removed (0x887A0005): {summary.device_removed} ocorrência(s). "
            + ("Breadcrumbs DRED capturados." if summary.dred_lines else "Ative LARP_D3D12_DRED=1.")
        )
    else:
        findings.append("Estabilidade GPU: 0 ocorrências de 0x887A0005 / Device Removed.")

    if summary.regions_errors > 0:
        findings.append(
            f"Anomalia de memória GPU (`larp_gpu::regions`): {summary.regions_errors} erros de sobreposição/leitura em faixa OWNED."
        )

    gameplay = [s for s in summary.samples if s.draws >= 500]
    heavy = [s for s in summary.samples if s.draws >= 3000]
    late_compiles = [s for s in gameplay if s.making > 0 and s.frame_ms > 100.0]
    if late_compiles:
        worst = max(late_compiles, key=lambda s: s.frame_ms)
        findings.append(
            f"Compilação de pipeline tardia sem orçamento: {len(late_compiles)} janela(s) com stall "
            f"(pior: {worst.frame_ms:.1f} ms, {worst.making} sendo feita(s)) -> teste LARP_PIPELINE_WAIT_MS=8."
        )

    if heavy:
        med_frame = percentile(sorted(s.frame_ms for s in heavy), 0.5)
        med_prep = percentile(sorted(s.prep_ms for s in heavy), 0.5)
        med_gpu = percentile(sorted(s.gpu_ms for s in heavy), 0.5)
        worst_gpu = max(s.gpu_ms for s in heavy)
        unexplained = max(0.0, med_frame - (med_prep + med_gpu))
        if worst_gpu >= 16.0:
            findings.append(
                f"GPU Limitado em cenas pesadas (>=3000 draws): GPU ms pico {worst_gpu:.1f} ms "
                f"(mediana {med_gpu:.1f} ms)."
            )
        if med_prep >= 6.0 or max(s.prep_ms for s in heavy) >= 12.0:
            findings.append(
                f"CPU Prep elevado em cenas pesadas: mediana {med_prep:.1f} ms, pico {max(s.prep_ms for s in heavy):.1f} ms."
            )
        if unexplained >= 12.0:
            findings.append(
                f"Lacuna CPU do Título / Sincronização: ~{unexplained:.1f} ms/quadro fora de Prep+GPU "
                "(investigar via larp-tracy: thread principal do jogo / BVH / espera entre submissões)."
            )

    if jsonl_records:
        shared_max = max((r.get("shared_vram_gb") or 0.0) for r in jsonl_records)
        vram_max = max((r.get("vram_used_gb") or 0.0) for r in jsonl_records)
        vram_budget = max((r.get("vram_budget_gb") or 0.0) for r in jsonl_records)
        if shared_max >= 0.5:
            findings.append(
                f"Pressão de VRAM / Shared: VRAM dedicada pico {vram_max:.2f}/{vram_budget:.2f} GB, "
                f"Shared VRAM pico {shared_max:.2f} GB."
            )

    return findings


def render_report(summary: LogSummary, jsonl_records: list[dict[str, Any]], multi_ai: bool) -> str:
    lines: list[str] = []
    gameplay = [s for s in summary.samples if s.draws >= 500]
    light = [s for s in summary.samples if 500 <= s.draws < 3000]
    heavy = [s for s in summary.samples if s.draws >= 3000]
    menus = [s for s in summary.samples if s.draws < 500]

    def fmt_regime(name: str, arr: list[FrameSample]) -> str:
        if not arr:
            return f"- **{name}:** sem amostras"
        fps_s = summarize_group([s.fps for s in arr])
        ms_s = summarize_group([s.frame_ms for s in arr])
        prep_s = summarize_group([s.prep_ms for s in arr])
        gpu_s = summarize_group([s.gpu_ms for s in arr])
        copy_s = summarize_group([s.copy_mb for s in arr])
        return (
            f"- **{name}** (n={len(arr)}): "
            f"FPS med `{fps_s['med']:.1f}` (p10 `{fps_s['p10']:.1f}`, min `{fps_s['min']:.1f}`, max `{fps_s['max']:.1f}`) | "
            f"Frame `{ms_s['med']:.1f}` ms (p95 `{ms_s['p95']:.1f}`, max `{ms_s['max']:.1f}`) | "
            f"Prep `{prep_s['med']:.1f}` ms (max `{prep_s['max']:.1f}`) | "
            f"GPU `{gpu_s['med']:.1f}` ms (max `{gpu_s['max']:.1f}`) | "
            f"Cópias `{copy_s['med']:.2f}` MB/f"
        )

    title = "## Pacote de Contexto Multi-IA — Telemetria LARP" if multi_ai else "=== Resumo de Telemetria LARP ==="
    lines.append(title)
    if summary.total_lines > 0:
        lines.append(
            f"- **Sessão:** `{summary.first_ts}` -> `{summary.last_ts}` UTC | "
            f"Console: `{summary.console or '?'}` | Res: `{summary.resolution or '?'}` | "
            f"Upscaler: `{summary.upscaler or '?'}` | GPU_UPLOAD: `{summary.gpu_upload or '?'}` | "
            f"ByteViews: `{summary.byte_views or '?'}` | ShaderReplace: `{summary.shaders_replaced}` | "
            f"Saída limpa: `{summary.clean_exit}`"
        )
        lines.append(fmt_regime("Menus/Loading (<500 draws)", menus))
        lines.append(fmt_regime("Gameplay Geral (>=500 draws)", gameplay))
        lines.append(fmt_regime("Leve/Interiores (500-2999 draws)", light))
        lines.append(fmt_regime("Mundo Aberto Pesado (>=3000 draws)", heavy))
        if summary.stutters:
            top_stutters = sorted(summary.stutters, key=lambda x: x[1], reverse=True)[:5]
            st_txt = ", ".join(f"{ts} ({longest:.0f} ms)" for ts, longest, _, _ in top_stutters)
            lines.append(f"- **Maiores engasgos (>=150 ms):** {len(summary.stutters)} ocorrências; top 5: {st_txt}")

    if jsonl_records:
        gp = [r for r in jsonl_records if (r.get("draws") or 0) >= 500]
        target = gp if gp else jsonl_records
        fps_j = summarize_group([float(r.get("fps") or 0.0) for r in target])
        vram_j = summarize_group([float(r.get("vram_used_gb") or 0.0) for r in target])
        ram_j = summarize_group([float(r.get("ram_gb") or 0.0) for r in target])
        lines.append(
            f"- **Stream JSONL** (amostras={len(jsonl_records)}, gameplay={len(gp)}): "
            f"FPS med `{fps_j['med']:.1f}` (p10 `{fps_j['p10']:.1f}`), "
            f"VRAM med `{vram_j['med']:.2f}` GB (max `{vram_j['max']:.2f}` GB), "
            f"RAM med `{ram_j['med']:.2f}` GB (max `{ram_j['max']:.2f}` GB)"
        )

    lines.append("- **Diagnóstico de Gargalos:**")
    for item in classify_bottlenecks(summary, jsonl_records):
        lines.append(f"  - {item}")

    if summary.dred_lines:
        lines.append("- **DRED / Breadcrumbs:**")
        for d in summary.dred_lines[:10]:
            lines.append(f"  - `{d}`")

    if not multi_ai and (summary.error_groups or summary.warn_groups):
        lines.append("- **Principais Erros/Avisos:**")
        for k, v in summary.error_groups.most_common(5):
            lines.append(f"  - [ERROR x{v}] {sanitize_text(k)}")
        for k, v in summary.warn_groups.most_common(5):
            lines.append(f"  - [WARN x{v}] {sanitize_text(k)}")

    return "\n".join(lines)


def watch_live(log_path: Path | None, jsonl_path: Path | None, interval: float) -> None:
    print("Monitor ao vivo iniciado (Ctrl+C para sair)...")
    last_jsonl_pos = 0
    last_record: dict[str, Any] | None = None
    last_log_lines = 0
    last_log_sample: FrameSample | None = None
    prev_width = 0

    if log_path and log_path.is_file():
        with log_path.open("r", encoding="utf-8", errors="replace") as f:
            last_log_lines = sum(1 for _ in f)
        print(f"  play.log detectado ({last_log_lines} linhas anteriores ignoradas; acompanhando novas linhas).")
    elif log_path:
        print(f"  aguardando play.log em {log_path}...")

    if jsonl_path and jsonl_path.is_file():
        print(f"  telemetry.jsonl detectado em {jsonl_path}.")
    elif jsonl_path:
        print(f"  aguardando telemetry.jsonl em {jsonl_path} (usando play.log como fallback quando houver novas amostras).")

    def print_status(msg: str) -> None:
        nonlocal prev_width
        pad = max(0, prev_width - len(msg))
        print(f"\r{msg}{' ' * pad}", end="", flush=True)
        prev_width = len(msg)

    try:
        while True:
            status_parts: list[str] = []
            if jsonl_path and jsonl_path.is_file():
                size = jsonl_path.stat().st_size
                if size < last_jsonl_pos:
                    last_jsonl_pos = 0
                    last_record = None
                with jsonl_path.open("r", encoding="utf-8", errors="replace") as f:
                    f.seek(last_jsonl_pos)
                    for line in f:
                        line = line.strip()
                        if line:
                            try:
                                last_record = json.loads(line)
                            except json.JSONDecodeError:
                                pass
                    last_jsonl_pos = f.tell()

            if log_path and log_path.is_file():
                with log_path.open("r", encoding="utf-8", errors="replace") as f:
                    all_lines = f.readlines()
                if len(all_lines) < last_log_lines:
                    last_log_lines = 0
                    last_log_sample = None
                if len(all_lines) > last_log_lines:
                    new_lines = [strip_ansi(x.rstrip("\r\n")) for x in all_lines[last_log_lines:]]
                    last_log_lines = len(all_lines)
                    for nl in new_lines:
                        fm = FRAME_RE.match(nl)
                        if fm:
                            last_log_sample = FrameSample(
                                ts=fm.group("ts"),
                                fps=float(fm.group("fps")),
                                frame_ms=float(fm.group("frame_ms")),
                                prep_ms=float(fm.group("prep_ms")),
                                copy_ms=float(fm.group("copy_ms")),
                                copy_mb=float(fm.group("copy_mb")),
                                gpu_ms=float(fm.group("gpu_ms")),
                                back_ms=float(fm.group("back_ms")),
                                back_mb=float(fm.group("back_mb")),
                                draws=int(fm.group("draws")),
                                dropped=int(fm.group("dropped")),
                                making=int(fm.group("making")),
                            )
                        elif " ERROR " in nl or "0x887A0005" in nl or ("DRED" in nl and "off" not in nl):
                            if prev_width > 0:
                                print()
                                prev_width = 0
                            print(f"[ALERTA LOG] {sanitize_text(nl)}")

            if last_record:
                fg = last_record.get("fg_fps")
                fg_txt = f" ({fg:.0f} FG)" if fg is not None else ""
                status_parts.append(
                    f"[JSONL] FPS {last_record.get('fps', 0):.1f}{fg_txt} | "
                    f"{last_record.get('frame_ms', 0):.1f} ms | "
                    f"Prep {last_record.get('prep_ms', 0):.1f} ms | "
                    f"GPU {last_record.get('gpu_ms', 0):.1f} ms ({last_record.get('gpu_busy_pct', 0):.0f}%) | "
                    f"VRAM {last_record.get('vram_used_gb', 0) or 0:.2f}/{last_record.get('vram_budget_gb', 0) or 0:.2f} GB | "
                    f"Pipes {last_record.get('pipelines_compiling', 0)}/{last_record.get('pipelines_queued', 0)}"
                )
            elif last_log_sample:
                s = last_log_sample
                status_parts.append(
                    f"[play.log] FPS {s.fps:.1f} | {s.frame_ms:.1f} ms | "
                    f"Prep {s.prep_ms:.1f} ms | GPU {s.gpu_ms:.1f} ms | "
                    f"Draws {s.draws} | Pipes {s.making}"
                )
            else:
                status_parts.append("[aguardando jogo] sem novas amostras ainda...")

            print_status(" | ".join(status_parts))
            time.sleep(interval)
    except KeyboardInterrupt:
        print("\nMonitor encerrado.")


def main() -> int:
    parser = argparse.ArgumentParser(description="Analisador de telemetria e logs do AconteseNvidia v1.1 (LARP)")
    parser.add_argument("--log", type=Path, help="Caminho para logs\\play.log")
    parser.add_argument("--jsonl", type=Path, help="Caminho para arquivo LARP_TELEMETRY_JSONL")
    parser.add_argument("--live", action="store_true", help="Acompanha telemetria e play.log em tempo real")
    parser.add_argument("--interval", type=float, default=0.5, help="Intervalo de polling em --live (segundos)")
    parser.add_argument("--multi-ai", action="store_true", help="Gera pacote enxuto e sanitizado para Multi-IA")
    args = parser.parse_args()

    if not args.log and not args.jsonl:
        parser.error("informe ao menos --log ou --jsonl")

    if args.live:
        watch_live(args.log, args.jsonl, max(0.2, args.interval))
        return 0

    summary = parse_play_log(args.log) if args.log else LogSummary()
    jsonl_records = parse_jsonl(args.jsonl) if args.jsonl else []
    print(render_report(summary, jsonl_records, args.multi_ai))
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    raise SystemExit(main())
