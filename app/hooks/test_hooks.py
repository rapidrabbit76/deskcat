import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent


class Hooks(unittest.TestCase):
    def test_removing_claude_does_not_orphan_custom_codex_home(self):
        with tempfile.TemporaryDirectory() as tmp:
            env={**os.environ,'HOME':tmp,'CODEX_HOME':tmp+'/custom'}
            cmd=['python3',ROOT/'install.py','--agent']
            subprocess.run(cmd+['codex'],env=env,check=True)
            env.pop('CODEX_HOME')
            subprocess.run(cmd+['claude'],env=env,check=True)
            subprocess.run(cmd+['claude','--remove'],env=env,check=True)
            self.assertTrue((Path(tmp)/'.local/bin/deskcat-event').is_file())
    def test_independent_agents(self):
        with tempfile.TemporaryDirectory() as tmp:
            home=Path(tmp)
            env={**os.environ,'HOME':tmp,'CODEX_HOME':str(home/'codex')}
            def run(*args):
                return subprocess.check_output(['python3',ROOT/'install.py',*args],env=env,text=True).strip()
            run('--agent','codex')
            self.assertFalse((home/'.claude/settings.json').exists())
            hooks=json.loads((home/'codex/hooks.json').read_text())['hooks']
            self.assertIn('codex done',hooks['Stop'][0]['hooks'][0]['command'])
            run('--agent','claude')
            run('--agent','codex','--remove')
            self.assertEqual(run('--agent','claude','--status'),'installed')
            self.assertEqual(run('--agent','codex','--status'),'missing')
            self.assertTrue((home/'.local/bin/deskcat-event').exists())
            (home/'.local/bin/deskcat-event').unlink()
            self.assertEqual(run('--agent','claude','--status'),'repair')
            run('--agent','claude')
            self.assertEqual(run('--agent','claude','--status'),'installed')
    def test_install_delivery_and_removal(self):
        # macOS sockaddr_un paths must fit in 104 bytes, including the fake home directory.
        with tempfile.TemporaryDirectory(dir='/tmp') as tmp:
            home = Path(tmp)
            env = {**os.environ, 'HOME': tmp}
            settings = home / '.claude/settings.json'
            settings.parent.mkdir()
            existing = {'model': 'kept', 'hooks': {'Stop': [{'hooks': [{'type':'command','command':'true'}]}]}}
            settings.write_text(json.dumps(existing))
            def install(*args):
                subprocess.run(['python3', ROOT/'install.py',*args],env=env,check=True)
            install()
            install()
            config = json.loads(settings.read_text())
            self.assertEqual(len(config['hooks']['Stop']),2)
            self.assertEqual(config['model'],'kept')
            directory = home/'Library/Application Support/DeskCat/hooks'
            directory.mkdir(parents=True,exist_ok=True)
            path = directory/'events.sock'
            with socket.socket(socket.AF_UNIX) as server:
                server.settimeout(2)
                server.bind(str(path))
                server.listen(16)
                def receive():
                    client,_=server.accept()
                    with client:
                        return client.recv(128).decode()
                for event,expected in [('UserPromptSubmit','start'),('Stop','done'),('PostToolUse','tool'),('PostToolUseFailure','error'),('PermissionRequest','ask'),('StopFailure','failed')]:
                    hook=next(h for g in config['hooks'][event] for h in g['hooks'] if 'deskcat-event' in h['command'])
                    self.assertTrue(hook['async'])
                    p=subprocess.Popen(hook['command'],shell=True,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE)
                    p.stdin.write(b'{"prompt":"private"}\n');p.stdin.close()
                    self.assertEqual(receive(),'claude '+expected+'\n')
                    self.assertEqual(p.wait(timeout=2),0)
                    self.assertEqual(p.stdout.read(),b'');p.stdout.close()
                plugin=home/'.config/opencode/plugins/deskcat/server.js'
                subprocess.run(['node','--input-type=module','-e',"""
                    import plugin from './server.js';
                    const events=['session.execution.started','session.tool.success','session.tool.failed','permission.asked','form.created','session.execution.succeeded','session.execution.failed'];
                    const stop=await plugin.setup({location:{directory:'/project'},event:{async *subscribe({types,signal}){
                        for(const type of events){if(!types.includes(type)) throw Error(type);yield {type,location:{directory:'/project'},data:{prompt:'private'}};}
                        yield {type:'session.tool.success',location:{directory:'/other'}};
                        yield {type:'session.text.delta'};
                    }}});
                    await new Promise(resolve=>setTimeout(resolve,150));stop();
                """],cwd=plugin.parent,env=env,check=True)
                self.assertCountEqual([receive() for _ in range(7)],['opencode '+s+'\n' for s in ['start','tool','error','ask','ask','done','failed']])
                server.settimeout(.15)
                with self.assertRaises(TimeoutError): server.accept()
            path.unlink()
            subprocess.run([home/'.local/bin/deskcat-event','done'],env=env,check=True,timeout=1)
            install('--remove')
            self.assertEqual(json.loads(settings.read_text()),existing)
            self.assertFalse(plugin.exists())


if __name__=='__main__':unittest.main()
