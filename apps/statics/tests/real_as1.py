# The roll-up of an assembly worked out apart from Statics, for tests/real_as1.rs: the STEP file is parsed here on its own,
# the uses are walked through NEXT_ASSEMBLY_USAGE_OCCURRENCE and ITEM_DEFINED_TRANSFORMATION, and each part counts with the
# volume and centroid that the program that wrote the file gives (its geometric validation properties), not with ours.
# python3 -I real_as1.py DENSITIES_JSON FILE...

import json, math, re, sys

def parse(path):
    text = open(path, encoding='latin-1').read()
    data = text[text.index('DATA;') + 5:]
    out = {}
    for m in re.finditer(r'#(\d+)\s*=\s*(.*?);\s*(?=#\d+\s*=|ENDSEC)', data, re.S):
        out[int(m.group(1))] = entity(' '.join(m.group(2).split()))
    return out

def skip(s, i):
    while i < len(s) and s[i] == ' ':
        i += 1
    return i

def value(s, i):
    i = skip(s, i)
    c = s[i]
    if c == '#':
        j = i + 1
        while j < len(s) and s[j].isdigit():
            j += 1
        return ('#', int(s[i + 1:j])), j
    if c == "'":
        j, buf = i + 1, ''
        while True:
            if s[j] == "'" and s[j + 1:j + 2] == "'":
                buf += "'"; j += 2
            elif s[j] == "'":
                return buf, j + 1
            else:
                buf += s[j]; j += 1
    if c == '(':
        return lst(s, i)
    if c in '$*':
        return None, i + 1
    if c == '.' and s[i + 1].isalpha():
        j = s.index('.', i + 1)
        return ('enum', s[i + 1:j]), j + 1
    m = re.match(r'[+-]?(\d+\.?\d*|\.\d+)([Ee][+-]?\d+)?', s[i:])
    if m:
        return float(m.group(0)), i + len(m.group(0))
    m = re.match(r'[A-Za-z_][A-Za-z_0-9]*', s[i:])
    name = m.group(0)
    args, j = lst(s, i + len(name))
    return ('typed', name.upper(), args), j

def lst(s, i):
    i = skip(s, i)
    assert s[i] == '(', s[i:i + 40]
    i += 1
    out = []
    while True:
        i = skip(s, i)
        if s[i] == ')':
            return out, i + 1
        if s[i] == ',':
            i += 1
            continue
        v, i = value(s, i)
        out.append(v)

def entity(body):
    body = body.strip()
    parts = {}
    if body.startswith('('):
        i = 1
        while True:
            i = skip(body, i)
            if body[i] == ')':
                break
            name = re.match(r'[A-Za-z_][A-Za-z_0-9]*', body[i:]).group(0)
            args, i = lst(body, i + len(name))
            parts[name.upper()] = args
    else:
        name = re.match(r'[A-Za-z_][A-Za-z_0-9]*', body).group(0)
        parts[name.upper()], _ = lst(body, len(name))
    return parts

def ref(v):
    return v[1] if isinstance(v, tuple) and v[0] == '#' else None

def num(v):
    if isinstance(v, float):
        return v
    if isinstance(v, tuple) and v[0] == 'typed':
        return num(v[2][0])
    return None

PREFIX = {None: 1.0, 'KILO': 1e3, 'CENTI': 1e-2, 'MILLI': 1e-3, 'MICRO': 1e-6, 'DECI': 1e-1}

def metres(e, ent):
    """What one of a length unit is in metres."""
    u = ent[e]
    if 'SI_UNIT' in u:
        p = u['SI_UNIT'][0]
        return PREFIX[p[1] if p else None]
    if 'CONVERSION_BASED_UNIT' in u:
        m = ent[ref(u['CONVERSION_BASED_UNIT'][1])]
        args = [a for a in m.values()][0]
        return num(args[0]) * metres(ref(args[1]), ent)
    raise ValueError('unit %d' % e)

def mm_of_context(c, ent):
    for r in ent[c].get('GLOBAL_UNIT_ASSIGNED_CONTEXT', [[]])[0]:
        if 'LENGTH_UNIT' in ent[ref(r)]:
            return metres(ref(r), ent) * 1000.
    return 1.0

def rep_args(r, ent):
    e = ent[r]
    for k, v in e.items():
        if k.endswith('REPRESENTATION') and len(v) >= 3:
            return v
    return None

def unit3(v):
    l = math.sqrt(sum(x * x for x in v))
    return [x / l for x in v]

def frame(a, ent, k):
    p = ent[a]['AXIS2_PLACEMENT_3D']
    at = [x * k for x in ent[ref(p[1])]['CARTESIAN_POINT'][1]]
    z = unit3(ent[ref(p[2])]['DIRECTION'][1]) if p[2] else [0., 0., 1.]
    x = ent[ref(p[3])]['DIRECTION'][1] if p[3] else ([1., 0., 0.] if abs(z[0]) < 0.9 else [0., 1., 0.])
    d = sum(x[i] * z[i] for i in range(3))
    x = unit3([x[i] - d * z[i] for i in range(3)])
    y = [z[1] * x[2] - z[2] * x[1], z[2] * x[0] - z[0] * x[2], z[0] * x[1] - z[1] * x[0]]
    return [[x[0], y[0], z[0], at[0]], [x[1], y[1], z[1], at[1]], [x[2], y[2], z[2], at[2]], [0., 0., 0., 1.]]

def mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]

def inv(t):
    r = [[t[j][i] for j in range(3)] for i in range(3)]
    p = [-sum(r[i][k] * t[k][3] for k in range(3)) for i in range(3)]
    return [r[0] + [p[0]], r[1] + [p[1]], r[2] + [p[2]], [0., 0., 0., 1.]]

def put(t, p):
    return [sum(t[i][k] * p[k] for k in range(3)) + t[i][3] for i in range(3)]

def roll(path, dens):
    ent = parse(path)
    by = lambda name: [(i, e[name]) for i, e in ent.items() if name in e]
    pds_of = {i: ref(a[2]) for i, a in by('PRODUCT_DEFINITION_SHAPE')}
    def product(pd):
        f = ref(ent[pd]['PRODUCT_DEFINITION'][2])
        p = [e for e in ent[f].values()][0]
        a = ent[ref(p[2])]['PRODUCT']
        return a[1] if a[1].strip() else a[0]
    reps = {}
    for i, a in by('SHAPE_DEFINITION_REPRESENTATION'):
        d = pds_of.get(ref(a[0]))
        if d is not None:
            reps.setdefault(d, set()).add(ref(a[1]))
    same = {}
    for i, a in by('SHAPE_REPRESENTATION_RELATIONSHIP'):
        if 'REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION' in ent[i]:
            continue
        x, y = ref(a[2]), ref(a[3])
        same.setdefault(x, set()).add(y); same.setdefault(y, set()).add(x)
    def closure(rs):
        out, todo = set(rs), list(rs)
        while todo:
            for r in same.get(todo.pop(), ()):
                if r not in out:
                    out.add(r); todo.append(r)
        return out
    kids = {}
    inside = set()
    for i, a in by('NEXT_ASSEMBLY_USAGE_OCCURRENCE'):
        kids.setdefault(ref(a[3]), []).append((i, ref(a[4])))
        inside.add(ref(a[4]))
    place = {}
    for i, a in by('CONTEXT_DEPENDENT_SHAPE_REPRESENTATION'):
        rel = ent[ref(a[0])]
        r1, r2 = ref(rel['REPRESENTATION_RELATIONSHIP'][2]), ref(rel['REPRESENTATION_RELATIONSHIP'][3])
        idt = ent[ref(rel['REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION'][0])]['ITEM_DEFINED_TRANSFORMATION']
        if pds_of.get(ref(a[1])) is not None:
            place[pds_of[ref(a[1])]] = (r1, r2, ref(idt[2]), ref(idt[3]))
    # The validation properties of the file: the volume and the centroid of each product, as the program that wrote it says.
    val = {}
    used = {}
    for i, a in by('PROPERTY_DEFINITION_REPRESENTATION'):
        used.setdefault(ref(a[0]), []).append(ref(a[1]))
    def target_of(d, deep=0):
        e = ent.get(d, {})
        if 'PRODUCT_DEFINITION_SHAPE' in e:
            return pds_of.get(d)
        if 'SHAPE_ASPECT' in e and deep < 4:
            return target_of(ref(e['SHAPE_ASPECT'][2]), deep + 1)
        return None
    for i, a in by('PROPERTY_DEFINITION'):
        what = ' '.join(x for x in a[:2] if isinstance(x, str)).lower()
        target = target_of(ref(a[2]))
        if target is None or not ('volume' in what or 'centroid' in what or 'centre' in what):
            continue
        what = 'centroid' if ('centroid' in what or 'centre' in what) else 'volume'

        for r in used.get(i, []):
            name, items, ctx = rep_args(r, ent)[:3]
            k = mm_of_context(ref(ctx), ent) if ctx and 'GLOBAL_UNIT_ASSIGNED_CONTEXT' in ent[ref(ctx)] else None
            for it in items:
                e = ent[ref(it)]
                if 'MEASURE_REPRESENTATION_ITEM' in e and what == 'volume':
                    m = e['MEASURE_REPRESENTATION_ITEM']
                    du = ent[ref(m[2])]['DERIVED_UNIT'][0]
                    f = 1.0
                    for el in du:
                        u, x = ent[ref(el)]['DERIVED_UNIT_ELEMENT']
                        f *= (metres(ref(u), ent) * 1000.) ** x
                    val.setdefault(target, {})['volume'] = num(m[1]) * f
                if 'CARTESIAN_POINT' in e and what == 'centroid':
                    val.setdefault(target, {})['centroid'] = [x * (k if k else 1.0) for x in e['CARTESIAN_POINT'][1]]
    pds = [i for i, _ in by('PRODUCT_DEFINITION')]
    roots = [p for p in pds if p not in inside]
    uses = []
    todo = [(r, [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]], product(r)) for r in roots]
    while todo:
        pd, t, path = todo.pop()
        if pd not in kids:
            uses.append((path, product(pd), pd, t))
            continue
        for nauo, child in kids[pd]:
            r1, r2, a, b = place[nauo]
            mine = closure(reps.get(child, ()))
            k1 = mm_of_context(ref(rep_args(r1, ent)[2]), ent)
            k2 = mm_of_context(ref(rep_args(r2, ent)[2]), ent)
            f1, f2 = frame(a, ent, k1), frame(b, ent, k2)
            step = mul(f1, inv(f2)) if (r2 in mine and r1 not in mine) else mul(f2, inv(f1))
            todo.append((child, mul(t, step), path + ' / ' + product(child)))
    out = {'uses': len(uses), 'parts': {}, 'mass': 0.0}
    mom = [0., 0., 0.]
    vol, vmom = 0., [0., 0., 0.]
    for path, part, pd, t in uses:
        v = val.get(pd, {})
        out['parts'][part] = v
        if 'volume' not in v or 'centroid' not in v:
            out['missing'] = out.get('missing', []) + [path]
            continue
        m = dens[part.lower()] * 1e-9 * v['volume']
        c = put(t, v['centroid'])
        out['mass'] += m
        vol += v['volume']
        for i in range(3):
            mom[i] += m * c[i]
            vmom[i] += v['volume'] * c[i]
    out['centre'] = [x / out['mass'] for x in mom] if out['mass'] else None
    out['volume'] = vol
    out['volume_centre'] = [x / vol for x in vmom] if vol else None
    top = val.get(roots[0], {}) if len(roots) == 1 else {}
    out['top'] = {'name': product(roots[0]) if roots else None, **top}
    return out

if __name__ == '__main__':
    dens = json.loads(sys.argv[1])
    print(json.dumps({p: roll(p, dens) for p in sys.argv[2:]}))
