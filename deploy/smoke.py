"""Initial-deployment smoke test, run from /opt/xvpn before changing bootstrap password."""
import base64, http.cookiejar, json, os, secrets, subprocess, time, urllib.request, urllib.error
from pathlib import Path
from tempfile import TemporaryDirectory

base = 'https://' + os.environ['PUBLIC_HOST']
def client():
    jar = http.cookiejar.CookieJar()
    agent = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
    def call(path, body=None, code=200, raw=False):
        req = urllib.request.Request(path if path.startswith(base+'/sub/') else base+path,
            data=None if body is None else json.dumps(body).encode(),
            headers={'Content-Type':'application/json','X-XVPN':'1'})
        try:
            with agent.open(req,timeout=24) as response:
                assert response.status==code
                return response.read() if raw else json.load(response)
        except urllib.error.HTTPError as e:
            if e.code != code:
                raise RuntimeError('HTTP status '+str(e.code)) from None
    return call

def traffic(p):
    with TemporaryDirectory() as d:
        conf = {"log":{"loglevel":"error"},"inbounds":[{"listen":"127.0.0.1","port":29081,"protocol":"socks","settings":{"auth":"noauth"}}],
                "outbounds":[{"protocol":"shadowsocks","settings":{"servers":[{"address":"127.0.0.1","port":8388,"method":p["method"],"password":p["password"]}]}}]}
        file = Path(d)/'client.json'
        file.write_text(json.dumps(conf))
        file.chmod(0o644)
        name = 'xvpn-test-'+secrets.token_hex(4)
        subprocess.run(['docker','run','--rm','-d','--name',name,'--network','host','-v',str(file)+':/test.json:ro',
                        '--entrypoint','/usr/local/bin/xray','xvpn-core','run','-c','/test.json'],check=True,stdout=subprocess.DEVNULL)
        try:
            time.sleep(2)
            return subprocess.run(['curl','--max-time','10','-fsS','--proxy','socks5h://127.0.0.1:29081',
                                   'https://example.com/','-o','/dev/null']).returncode==0
        finally:
            subprocess.run(['docker','stop',name],stdout=subprocess.DEVNULL)
admin = client()
admin('/api/login',{'username':'admin','password':Path('secrets/bootstrap').read_text().strip()})
print('admin login OK',flush=True)
person = {'username':'test_'+secrets.token_hex(4),'password':secrets.token_urlsafe(20)}
admin('/api/manage',dict(action='create',quota=1024**3,**person))
uid = next(u['id'] for u in admin('/api/summary')['users'] if u['username']==person['username'])
try:
    user = client()
    user('/api/login',person)
    user('/api/manage',{'action':'reset','id':uid},403)
    p = user('/api/summary')['profile']
    url = p['url']
    assert base64.b64decode(user(url,raw=True)).decode()==p['uri']
    assert json.loads(user(url+'?format=singbox',raw=True))['outbounds'][0]['password']==p['password']
    for c in ['clash','mihomo','stash']:
        assert b'proxies:' in user(url+'?format='+c,raw=True)
    print('user login, admin isolation and subscriptions OK',flush=True)
    time.sleep(12)
    current = user('/api/summary')
    print('node',current['status'],flush=True)
    routed = traffic(p)
    time.sleep(15)
    used = user('/api/summary')['me']['used']
    print('HTTPS over SS',routed,'usage',used,flush=True)
    admin('/api/manage',dict(action='rotate',id=uid))
    user(url,code=404)
    p2 = user('/api/summary')['profile']
    assert p2['password']!=p['password']
    admin('/api/manage',dict(action='edit',id=uid,enabled=False))
    user('/api/summary',code=401)
    user(p2['url'],code=404)
    print('rotation, disable, session invalidation OK',flush=True)
    assert routed and used>0 and current['status']['online']
finally:
    admin('/api/manage',dict(action='delete',id=uid))
    admin('/api/logout',{})
    print('test user removed',flush=True)
