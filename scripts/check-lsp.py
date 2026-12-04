#!/usr/bin/env python3
"""Probe real rust-analyzer completion/hover over stdio; no editor required."""
import json
import re
import subprocess

from lsp_probe import Analyzer, ROOT, completion_labels, position

with Analyzer() as analyzer:
    source=(ROOT/'crates/plico/examples/settings.rs').read_text()
    cases=[('component constructor','text(ui, "Settings")','tex','text'),('component builder','.font_size(if large { 28 } else { 20 })','.font_s','font_size'),('layout header','.padding(16)','.padd','padding'),('clock API','text(ui, "Settings")','ui.no','now'),('frame request','text(ui, "Settings")','ui.request_anim','request_animation_frame')]
    settings_path=ROOT/'crates/plico/examples/settings.rs'
    cases=[(label,settings_path,source,old,prefix,expected) for label,old,prefix,expected in cases]
    custom_path=ROOT/'crates/plico/examples/custom_widget.rs'
    custom=custom_path.read_text()
    cases += [('context-first button builder',custom_path,custom,'.primary()','.pri','primary'),
              ('context-first function from prelude',custom_path,custom,'button(cx).text("Save")','butt','button'),
              ('context-first base builder',custom_path,custom,'.padding(m.space(3))','.padd','padding'),
              ('context-first children body',custom_path,custom,'text(cx, label)','tex','text'),
              ('custom component function',custom_path,custom,'status_action(cx, "Custom component")','status_act','status_action'),
              ('UiContext methods',custom_path,custom,'cx.theme()','cx.the','theme'),
              ('formatted text builder',custom_path,custom,'.font_size(18)','.font_s','font_size'),
              ('switch disabled configuration',custom_path,custom,'.disabled(false)','.disa','disabled'),
              ('switch motion configuration',custom_path,custom,'.motion(Motion::Smooth)','.mot','motion'),
              ('checkbox response',custom_path,custom,'.response()','.res','response'),
              ('generated icon constructor',custom_path,custom,'icon(cx, &icons::FOLDER)','ico','icon'),
              ('SVG icon color',custom_path,custom,'.color(Color::Muted)','.col','color'),
              ('generated Lucide asset constant',custom_path,custom,'icons::SEARCH','icons::SEAR','SEARCH')]
    composed_path=ROOT/'crates/plico/tests/composite_widgets.rs'
    composed=composed_path.read_text()
    cases += [('composed disclosure function',composed_path,composed,'collapsible','collap','collapsible'),
              ('composed progress inside keyed closure',composed_path,composed,'progress(cx, "Download", value)','progr','progress')]
    input_path=ROOT/'crates/plico/tests/text_input.rs'
    input_source=input_path.read_text()
    cases += [('native text input placeholder',input_path,input_source,'.placeholder("Enter password")','.place','placeholder'),
              ('native text input response',input_path,input_source,'.response()','.res','response')]
    modal_path=ROOT/'apps/gallery/src/lib.rs'
    modal_source=modal_path.read_text()
    cases += [('modal title builder',modal_path,modal_source,'.title(l.text("workspace-preferences", "Workspace preferences"))','.tit','title'),
              ('modal close context method',modal_path,modal_source,'ui.close_modal()','ui.close_m','close_modal')]
    gallery_path=ROOT/'apps/gallery/src/lib.rs'
    gallery_source=gallery_path.read_text()
    cases += [('shader animated builder',gallery_path,gallery_source,'.animated(true)','.anim','animated'),
              ('shader uniforms builder',gallery_path,gallery_source,'.values(&[(0.8 + current_exposure * 0.7) as f32])','.val','values')]
    cases += [('slider step builder',gallery_path,gallery_source,'.step(0.05)','.ste','step')]
    cases += [('popover builder',gallery_path,gallery_source,'.close_popover()', '.close_pop', 'close_popover'),
              ('popover constructor',gallery_path,gallery_source,'plico::widgets::popover(ui, &mut self.quick_settings, l.text("quick-settings", "Quick settings"))','plico::widgets::popo','popover')]
    cases += [('select width builder',gallery_path,gallery_source,'.width(132.)','.wid','width'),
              ('menu item icon builder',gallery_path,gallery_source,'.icon(&crate::icons::PLUS)','.ico','icon'),
              ('select constructor',gallery_path,gallery_source,'plico::widgets::select','plico::widgets::sel','select')]
    cases += [('tooltip constructor',gallery_path,gallery_source,'plico::widgets::tooltip','plico::widgets::tool','tooltip'),
              ('tooltip content builder',gallery_path,gallery_source,'plico::widgets::tooltip(ui, l.text("add-one-to-the-counter", "Add one to the counter"))','plico::widgets::tooltip(ui, l.text("add-one-to-the-counter", "Add one to the counter")).chi','children')]
    button_path=ROOT/'crates/plico/tests/button_content.rs'
    button_source=button_path.read_text()
    cases += [('button text content',button_path,button_source,'.text("Save")','.te','text'),
              ('button icon content',button_path,button_source,'.icon(&icons::SAVE)','.ico','icon'),
              ('button accessible name',button_path,button_source,'.aria_label("Settings")','.aria','aria_label')]
    results=[]
    for label,path,source,old,prefix,expected in cases:
        # Formatting can insert whitespace between Rust tokens. Keep string tokens opaque.
        tokens=re.findall(r'"(?:\\.|[^"\\])*"|\w+|[^\s]',old)
        match=re.search(r'\s*'.join(re.escape(token) for token in tokens),source)
        assert match,(old,source)
        start,end=match.span();content=source[:start]+prefix+source[end:];offset=start+len(prefix)
        uri=path.as_uri()
        analyzer.notify('textDocument/didOpen',{'textDocument':{'uri':uri,'languageId':'rust','version':1,'text':content}})
        pos=position(content, offset)
        result=analyzer.request('textDocument/completion', {'textDocument':{'uri':uri},'position':pos})
        labels=completion_labels(result);found=any(re.split(r'\(| = ',x,maxsplit=1)[0]==expected for x in labels)
        results.append({'case':label,'expected':expected,'found':found,'labels':labels})
        analyzer.notify('textDocument/didClose',{'textDocument':{'uri':uri}})
    report={'server':subprocess.check_output(['rust-analyzer','--version'],text=True).strip(),'cases':results}
    path=ROOT/'reports/macros/lsp.json';path.parent.mkdir(parents=True,exist_ok=True);path.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2),flush=True)
    assert all(r['found'] for r in results),'completion regression'
