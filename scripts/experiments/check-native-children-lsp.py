#!/usr/bin/env python3
"""Probe real rust-analyzer completion/hover over stdio; no editor required."""
import json
import subprocess
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from lsp_probe import Analyzer, ROOT, completion_labels, position

with Analyzer() as analyzer:
    path=ROOT/'crates/plico/examples/native_children.rs'
    source=path.read_text()
    cases=[(label,path,source,old,prefix,expected) for label,old,prefix,expected in [
        ('native layout header','.padding(20)','.padd','padding'),
        ('native children method','.children(|cx| {','.child','children'),
        ('nested builder','.primary()','.pri','primary'),
        ('context inside children','button(cx).text("Save")','cx.the','theme'),
        ('widget function','button(cx).text("Save")','butt','button'),
    ]]
    results=[]
    for label,path,source,old,prefix,expected in cases:
        assert old in source,(old,source)
        start=source.index(old);content=source[:start]+prefix+source[start+len(old):];offset=start+len(prefix)
        uri=path.as_uri()
        analyzer.notify('textDocument/didOpen',{'textDocument':{'uri':uri,'languageId':'rust','version':1,'text':content}})
        pos=position(content, offset)
        result=analyzer.request('textDocument/completion', {'textDocument':{'uri':uri},'position':pos})
        labels=completion_labels(result);found=any(x.split('(')[0]==expected for x in labels)
        results.append({'case':label,'expected':expected,'found':found,'labels':labels})
        analyzer.notify('textDocument/didClose',{'textDocument':{'uri':uri}})
    report={'server':subprocess.check_output(['rust-analyzer','--version'],text=True).strip(),'cases':results}
    path=ROOT/'reports/macros/native-children-lsp.json';path.parent.mkdir(parents=True,exist_ok=True);path.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2),flush=True)
    assert all(r['found'] for r in results), 'native children completion regression'
