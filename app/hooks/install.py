"""Install the DeskCat integrations for the current user."""
import argparse
import hashlib
import os
import sys
import json
from pathlib import Path
from tempfile import NamedTemporaryFile
from time import time_ns

home = Path.home()
root = Path(__file__).resolve().parent
configs = {'claude': home / '.claude/settings.json',
           'codex': Path(os.environ.get('CODEX_HOME') or home / '.codex') / 'hooks.json'}
plugin = home / '.config/opencode/plugins/deskcat'
helper = home / '.local/bin/deskcat-event'
signals = {'UserPromptSubmit':'start', 'PostToolUse':'tool', 'PostToolUseFailure':'error',
           'PermissionRequest':'ask', 'Stop':'done', 'StopFailure':'failed'}


def replace(path, data, mode):
    path.parent.mkdir(parents=True,exist_ok=True)
    with NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        tmp.write(data)
    source = Path(tmp.name)
    source.chmod(mode)
    source.replace(path)


legacy = {'deskcat-event':'7db620643885a5b392d8374e1f3c723c81c8765158e1d9eb6a6b5096f2eceb73',
          'server.js':'19c332426365303647b85e4a544ec6de6493e015934bfd7e838554adde60811d'}


def managed_file(source, dest):
    if dest.is_symlink() or dest.parent.is_symlink():
        raise ValueError(f'심볼릭 링크 확인 필요: {dest}')
    if not dest.exists():
        return 'missing'
    data = dest.read_bytes()
    if data == source.read_bytes():
        return 'repair' if dest == helper and not os.access(dest, os.X_OK) else 'installed'
    if hashlib.sha256(data).hexdigest() == legacy.get(dest.name):
        return 'repair'
    raise ValueError(f'직접 수정한 파일 확인 필요: {dest}')


def group(agent, signal):
    command = f'"$HOME/.local/bin/deskcat-event" {agent} {signal}'
    hook = {'type':'command', 'command':command, 'timeout':2}
    if agent == 'claude':
        hook['async'] = True
    return {'hooks':[hook]}


def configure(agent, remove, status):
    if agent == 'opencode':
        files = [(root/'opencode'/name, plugin/name) for name in ('server.js','package.json')]
        states = [managed_file(src,dst) for src,dst in files]
        if status:
            return states[0] if len(set(states)) == 1 else 'repair'
        for src,dst in files:
            if remove:
                dst.unlink(missing_ok=True)
            elif src.read_bytes() != (dst.read_bytes() if dst.exists() else None):
                replace(dst,src.read_bytes(),0o644)
        if remove and plugin.exists() and not any(plugin.iterdir()):
            plugin.rmdir()
        return

    settings = configs[agent]
    if settings.is_symlink():
        raise ValueError(f'심볼릭 링크 확인 필요: {settings}')
    original = settings.read_bytes() if settings.exists() else None
    config = json.loads(original if original is not None else b'{}')
    hooks = config.setdefault('hooks', {})
    found = current = total = 0
    for event,signal in signals.items():
        if agent == 'codex' and event in ('PostToolUseFailure','StopFailure'):
            continue
        total += 1
        target = group(agent,signal)
        owned = [target]
        if agent == 'claude':
            old = group(agent,signal)
            old['hooks'][0]['command'] = f'"$HOME/.local/bin/deskcat-event" {signal}'
            owned.append(old)
        groups = hooks.get(event,[])
        if not isinstance(groups,list):
            raise ValueError(f'{event} 설정 형식 오류')
        current += target in groups
        found += any(g in owned for g in groups)
        if not remove and target in groups and sum(g in owned for g in groups)==1:
            continue
        if remove and not any(g in owned for g in groups):
            continue
        keep = [g for g in groups if g not in owned]
        if not remove:
            keep.append(target)
        if keep:
            hooks[event] = keep
        else:
            hooks.pop(event,None)
    if status and not found:
        return 'missing'
    state = managed_file(root/'deskcat-event',helper)
    if status:
        return 'installed' if current==total and state=='installed' else 'repair'
    if not remove and state!='installed':
        replace(helper,(root/'deskcat-event').read_bytes(),0o755)
    if not hooks:
        config.pop('hooks',None)
    if (not remove or found) and config != json.loads(original or b'{}'):
        if original is not None:
            backup=home/'Library/Application Support/DeskCat/backups'/f'{agent}-hooks-{time_ns()}.json'
            replace(backup,original,0o600)
        if (settings.read_bytes() if settings.exists() else None)!=original:
            raise ValueError('설정이 바뀌었습니다. 다시 실행하세요.')
        replace(settings,(json.dumps(config,indent=2,ensure_ascii=False)+'\n').encode(),0o600)
    # Another CODEX_HOME may still reference the shared, otherwise inert helper.


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--remove',action='store_true')
    parser.add_argument('--agent',choices=['claude','opencode','codex'])
    parser.add_argument('--status',action='store_true')
    args=parser.parse_args()
    for agent in ([args.agent] if args.agent else ['claude','opencode']):
        try:
            result=configure(agent,args.remove,args.status)
            if args.status: print(result)
        except (ValueError,OSError,TypeError,AttributeError) as error:
            sys.exit(str(error))
