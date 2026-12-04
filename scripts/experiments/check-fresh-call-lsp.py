#!/usr/bin/env python3
"""Probe real rust-analyzer completion/hover over stdio; no editor required."""
import json
import subprocess
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from lsp_probe import Analyzer, ROOT, completion_labels, position

with Analyzer() as analyzer:
    path=ROOT/'crates/plico/examples/operator_layout.rs'
    native=(ROOT/'crates/plico/examples/native_children.rs').read_text()
    shapes=[('native + component',native),
        ('native standalone',native.replace('#[component]\n','')),
        ('operator children',path.read_text())]
    snippets=[('new function prefix','te$'),('new function with semicolon','te$;'),
        ('open call, no closing paren','text($'),('auto-paired call, no semicolon','text($)'),
        ('auto-paired call, semicolon','text($);'),('context prefix, no semicolon','text(c$)'),
        ('context prefix, semicolon','text(c$);'),('second argument','text(cx, $);')]
    rows=[]
    for syntax,source in shapes:
        # Insert before an existing statement, as in the user's actual edit.
        anchors=[('root',source.index('text(cx,'))]
        if 'button(cx).text("Save")' in source:
            anchors.append(('nested',source.index('button(cx).text("Save")')))
        for location,anchor in anchors:
            for case,snippet in snippets:
                cursor=snippet.index('$')
                insertion=snippet.replace('$','')+'\n            '
                content=source[:anchor]+insertion+source[anchor:]
                offset=anchor+cursor
                uri=path.as_uri()
                analyzer.notify('textDocument/didOpen',{'textDocument':{'uri':uri,'languageId':'rust','version':1,'text':source}})
                analyzer.notify('textDocument/didChange',{'textDocument':{'uri':uri,'version':2},'contentChanges':[{'text':content}]})
                pos=position(content, offset)
                result=analyzer.request('textDocument/completion', {'textDocument':{'uri':uri},'position':pos,'context':{'triggerKind':1}})
                labels=completion_labels(result)
                sig=analyzer.request('textDocument/signatureHelp', {'textDocument':{'uri':uri},'position':pos})
                signatures=sig.get('signatures',[]) if sig else []
                row={'syntax':syntax,'location':location,'case':case,'text_completion':any(x.split('(')[0]=='text' for x in labels),
                    'cx_completion':'cx' in labels,'signature':bool(signatures),'labels':labels,'signature_result':sig}
                rows.append(row)
                print(syntax+' / '+location+' / '+case+': text='+str(row['text_completion'])+' cx='+str(row['cx_completion'])+' signature='+str(row['signature']),flush=True)
                analyzer.notify('textDocument/didClose',{'textDocument':{'uri':uri}})
    report={'server':subprocess.check_output(['rust-analyzer','--version'],text=True).strip(),'cases':rows}
    out=ROOT/'reports/macros/fresh-call-lsp.json';out.parent.mkdir(parents=True,exist_ok=True);out.write_text(json.dumps(report,indent=2)+'\n')
    for row in rows:
        # Native children are recorded as a baseline: incomplete calls can show
        # the enclosing children signature. Require exact text signatures for the DSL.
        if row['syntax']=='operator children':
            if row['case'].startswith('new function'):
                assert row['text_completion'],row
            else:
                signatures=(row['signature_result'] or {}).get('signatures',[])
                assert any(signature['label'].startswith(('fn text','text(')) for signature in signatures),row
                if row['case']!='second argument':assert row['cx_completion'],row
    print('PASS: fresh-call recovery in native children and double-semicolon components',flush=True)
