#!/usr/bin/env python3
"""Probe real rust-analyzer completion/hover over stdio; no editor required."""
import json
import subprocess
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from lsp_probe import Analyzer, ROOT, completion_labels, position

with Analyzer("UiContext") as analyzer:
    path=ROOT/'crates/plico/examples/operator_children.rs'
    source=path.read_text() + '\n#[component]\nfn renamed_probe(cx: &mut UiContext) { column(cx) + |inner| { text(inner, "Renamed").font_size(17); }; }\n'
    uri=path.as_uri(); version=0
    def open_text(content):
        global version
        version+=1
        analyzer.notify('textDocument/didOpen',{'textDocument':{'uri':uri,'languageId':'rust','version':version,'text':content}})
    results=[]
    cases=[
        ('layout chain','.padding(20)','.padd','padding'),
        ('widget function inside operator','text(cx, title)','tex','text'),
        ('nested widget function','text(cx, "Nested")','tex','text'),
        ('builder method','.primary()','.pri','primary'),
        ('context method inside operator','text(cx, title)','cx.the','theme'),
        ('context method inside nested operator','text(cx, "Nested")','cx.the','theme'),
        ('captured local inside operator','text(cx, title)','text(cx, tit','title'),
        ('mutable capture inside operator','*count += 1','*cou','count'),
        ('renamed context inside operator','text(inner, "Renamed")','inner.the','theme'),
        ('renamed context widget builder','.font_size(17)','.font_s','font_size'),
    ]
    # Run both under #[component] and as an ordinary Rust function.
    for macro in [True,False]:
        base=source if macro else source.replace('#[component]\n','')
        for label,old,prefix,expected in cases:
            start=base.index(old); content=base[:start]+prefix+base[start+len(old):]
            open_text(content)
            result=analyzer.request('textDocument/completion', {'textDocument':{'uri':uri},'position':position(content,start+len(prefix))})
            labels=completion_labels(result)
            found=any(x.split('(')[0].split(':')[0].strip()==expected for x in labels)
            results.append({'case':label,'component':macro,'expected':expected,'found':found,'labels':labels})
            analyzer.notify('textDocument/didClose',{'textDocument':{'uri':uri}})
        open_text(base)
        offset=base.index('cx, "Nested"')
        hover=analyzer.request('textDocument/hover', {'textDocument':{'uri':uri},'position':position(base,offset)})
        results.append({'case':'nested context hover','component':macro,'found':'UiContext' in json.dumps(hover),'response':hover})
        offset=base.index('text(cx, "Nested")')+1
        definition=analyzer.request('textDocument/definition', {'textDocument':{'uri':uri},'position':position(base,offset)})
        results.append({'case':'nested text definition','component':macro,'found':bool(definition),'response':definition})
        # Insert a fresh text( call exactly as when typing; keep the suffix intact.
        analyzer.notify('textDocument/didClose',{'textDocument':{'uri':uri}})
        start=base.index('text(cx, "Nested")')
        content=base[:start]+'text('+base[start+len('text(cx, "Nested")'):]
        open_text(content)
        signature=analyzer.request('textDocument/signatureHelp', {'textDocument':{'uri':uri},'position':position(content,start+5)})
        results.append({'case':'fresh text( signature help','component':macro,'found':bool(signature and signature.get('signatures')),'response':signature})
        analyzer.notify('textDocument/didClose',{'textDocument':{'uri':uri}})
    report={'server':subprocess.check_output(['rust-analyzer','--version'],text=True).strip(),'cases':results}
    output=ROOT/'reports/macros/operator-children-lsp.json';output.parent.mkdir(parents=True,exist_ok=True);output.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps({'server':report['server'],'cases':[{k:r[k] for k in ('case','component','found')} for r in results]},indent=2),flush=True)
    assert all(r['found'] for r in results), 'operator children LSP regression'
