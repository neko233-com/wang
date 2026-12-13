// Wang2C++ runtime. Embedded into every generated translation unit so the
// emitted executable has no dependency on the Wang toolchain.
#pragma once
#ifdef _WIN32
#ifndef NOMINMAX
#define NOMINMAX
#endif
#endif
#include <algorithm>
#include <array>
#include <atomic>
#include <cctype>
#include <cerrno>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <chrono>
#include <condition_variable>
#include <ctime>
#include <filesystem>
#include <fstream>
#include <functional>
#include <initializer_list>
#include <initializer_list>
#include <iostream>
#include <map>
#include <memory>
#include <mutex>
#include <queue>
#include <random>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <unordered_map>
#include <utility>
#include <vector>
#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
#pragma comment(lib, "ws2_32.lib")
#else
#include <sys/socket.h>
#include <sys/types.h>
#include <sys/time.h>
#include <netdb.h>
#include <netinet/in.h>
#include <unistd.h>
#endif

namespace wang {

inline thread_local long long w_worker_id = 1;
inline size_t w_pool_size();

struct WByteWindow {
    std::shared_ptr<std::string> storage;
    size_t offset, length;
    char* data() const { return storage->data() + offset; }
    std::string_view view() const { return {data(), length}; }
};
inline std::string w_hex_lower(const std::string& bytes);

struct WValue {
    enum class Kind { Nil, Bool, Int, Float, Str, Array, Object, Bytes };
    Kind kind = Kind::Nil;
    bool b = false;
    long long i = 0;
    double f = 0.0;
    std::string s;
    std::shared_ptr<std::vector<WValue>> arr;
    std::shared_ptr<std::map<std::string, WValue>> obj;
    std::shared_ptr<WByteWindow> buf;
    // Only language-level JSON handles have this field. Children are raw
    // JSON trees, never references back into their parents.
    std::shared_ptr<WValue> json_root;
    std::string cls;

    static WValue nil() { return WValue{}; }
    static WValue boolean(bool v) {
        WValue x;
        x.kind = Kind::Bool;
        x.b = v;
        return x;
    }
    static WValue integer(long long v) {
        WValue x;
        x.kind = Kind::Int;
        x.i = v;
        return x;
    }
    static WValue floating(double v) {
        WValue x;
        x.kind = Kind::Float;
        x.f = v;
        return x;
    }
    static WValue str(std::string v) {
        WValue x;
        x.kind = Kind::Str;
        x.s = std::move(v);
        return x;
    }
    static WValue bytes(std::string data) {
        WValue v;
        v.kind = Kind::Bytes;
        v.cls = "byte[]";
        auto storage = std::make_shared<std::string>(std::move(data));
        v.buf = std::make_shared<WByteWindow>(WByteWindow{storage, 0, storage->size()});
        return v;
    }
    static WValue array();
    static WValue object(std::string cls_name);
    bool is_nil() const { return kind == Kind::Nil; }
    bool is_number() const { return kind == Kind::Int || kind == Kind::Float; }
    double number() const { return kind == Kind::Int ? static_cast<double>(i) : f; }
};

// Borrow only for the synchronous call expression. Generated functions copy
// parameters into WValue locals, including values retained by callbacks.
// Never store this view; a braced argument list lives until the semicolon.
class WArgs {
    const WValue* data_;
    size_t size_;
public:
    WArgs(const std::initializer_list<WValue>& values)
        : data_(values.begin()), size_(values.size()) {}
    // Interface dispatchers can assemble an argument vector at runtime.
    WArgs(const std::vector<WValue>& values)
        : data_(values.data()), size_(values.size()) {}
    WArgs(const WArgs&) = delete;
    WArgs& operator=(const WArgs&) = delete;
    const WValue& operator[](size_t index) const { return data_[index]; }
    bool empty() const { return size_ == 0; }
    size_t size() const { return size_; }
    const WValue* begin() const { return data_; }
    const WValue* end() const { return size_ ? data_ + size_ : data_; }
};

inline WValue WValue::array() {
    WValue x;
    x.kind = Kind::Array;
    x.arr = std::make_shared<std::vector<WValue>>();
    x.cls = "List";
    return x;
}

inline WValue WValue::object(std::string cls_name) {
    WValue x;
    x.kind = Kind::Object;
    x.obj = std::make_shared<std::map<std::string, WValue>>();
    x.cls = std::move(cls_name);
    // Maps keep their typed insertion order across aliases. The object
    // index alone sorts keys and loses their Wang types.
    if (x.cls == "Map") x.arr = std::make_shared<std::vector<WValue>>();
    return x;
}

// Expand "1.5e+20" / "1e-07" into the positional form the interpreter
// produces: Rust's `{}` for f64 never uses an exponent.
inline std::string w_expand_exponent(std::string text) {
    size_t e = text.find_first_of("eE");
    if (e == std::string::npos) {
        return text;
    }
    int exp10 = std::atoi(text.c_str() + (long)e + 1);
    std::string mant = text.substr(0, e);
    bool neg = false;
    if (!mant.empty() && (mant[0] == '-' || mant[0] == '+')) {
        neg = mant[0] == '-';
        mant.erase(0, 1);
    }
    std::string digits;
    int point;
    size_t dot = mant.find('.');
    if (dot == std::string::npos) {
        digits = mant;
        point = (int)digits.size() + exp10;
    } else {
        std::string ip = mant.substr(0, dot);
        std::string fp = mant.substr(dot + 1);
        point = (int)ip.size() + exp10;
        digits = ip + fp;
    }
    size_t first = digits.find_first_not_of('0');
    if (first == std::string::npos) {
        return neg ? "-0" : "0";
    }
    if (first > 0) {
        point -= (int)first;
        digits.erase(0, first);
    }
    std::string out;
    if (point <= 0) {
        out = "0." + std::string((size_t)(-point), '0') + digits;
    } else if (point >= (int)digits.size()) {
        out = digits + std::string((size_t)(point - (int)digits.size()), '0');
    } else {
        out = digits.substr(0, (size_t)point) + "." + digits.substr((size_t)point);
    }
    return neg ? "-" + out : out;
}

// format_float() from crates/wang-core/src/value.rs, byte for byte: NaN/Inf
// spellings, one fractional digit for integral magnitudes below 1e16, and
// otherwise the shortest decimal that round-trips to the same double.
inline std::string w_float_text(double v) {
    if (std::isnan(v)) return "NaN";
    if (std::isinf(v)) return v < 0 ? "-Inf" : "Inf";
    if (std::fabs(v) < 1e16 && std::trunc(v) == v) {
        std::ostringstream out;
        out << std::fixed;
        out.precision(1);
        out << v;
        return out.str();
    }
    for (int prec = 1; prec <= 17; ++prec) {
        std::ostringstream out;
        out.precision(prec);
        out << v;
        std::string text = out.str();
        const char *begin = text.c_str();
        char *end = 0;
        double back = std::strtod(begin, &end);
        if (end != begin && *end == '\0' && back == v) {
            return w_expand_exponent(text);
        }
    }
    std::ostringstream out;
    out.precision(17);
    out << v;
    return w_expand_exponent(out.str());
}


inline WValue w_json_root(WValue value) {
    if (value.json_root) return value;
    WValue handle;
    handle.json_root = std::make_shared<WValue>(std::move(value));
    return handle;
}

inline const WValue& w_json_raw(const WValue& value) {
    return value.json_root ? *value.json_root : value;
}

inline std::string w_json_write(const WValue& v, int indent, int depth);
inline std::string w_display(const WValue& v);

inline std::string w_display(const WValue& v) {
    if (v.json_root) return w_json_write(*v.json_root, 0, 0);
    switch (v.kind) {
        case WValue::Kind::Bytes:
            return (v.cls == "memview" ? "memview(" + std::to_string(v.buf->length) + ") " : "")
                + std::string("b\"") + w_hex_lower(std::string(v.buf->view())) + "\"";
        case WValue::Kind::Nil:
            return "";
        case WValue::Kind::Bool:
            return v.b ? "true" : "false";
        case WValue::Kind::Int:
            return std::to_string(v.i);
        case WValue::Kind::Float:
            return w_float_text(v.f);
        case WValue::Kind::Str:
            return v.s;
        case WValue::Kind::Array: {
            std::string out = "[";
            for (size_t n = 0; n < v.arr->size(); ++n) {
                if (n) out += ", ";
                out += w_display((*v.arr)[n]);
            }
            return out + "]";
        }
        case WValue::Kind::Object: {
            if (v.cls == "Map") {
                std::string out = "{";
                bool first = true;
                for (const auto& original : *v.arr) {
                    const auto key = w_display(original);
                    if (!first) out += ", ";
                    first = false;
                    out += key + ": " + w_display(v.obj->at(key));
                }
                return out + "}";
            }
            std::string out = v.cls + " { ";
            bool first = true;
            for (const auto& [key, value] : *v.obj) {
                if (!first) out += ", ";
                first = false;
                out += key + ": " + w_display(value);
            }
            return out + " }";
        }
    }
    return "";
}

inline std::string w_type_name(const WValue& v) {
    if (v.json_root) return "json";
    switch (v.kind) {
        case WValue::Kind::Bytes: return v.cls;
        case WValue::Kind::Nil: return "void";
        case WValue::Kind::Bool: return "bool";
        case WValue::Kind::Int: return "i64";
        case WValue::Kind::Float: return "f64";
        case WValue::Kind::Str: return "string";
        case WValue::Kind::Array: return v.cls;
        case WValue::Kind::Object: return v.cls;
    }
    return "void";
}

inline WValue w_default(const std::string& ty) {
    if (ty == "json") return w_json_root(WValue::nil());
    if (ty == "bool") return WValue::boolean(false);
    if (ty == "string") return WValue::str("");
    if (ty == "f32" || ty == "f64") return WValue::floating(0.0);
    if (ty.rfind("i8", 0) == 0 || ty.rfind("i16", 0) == 0 || ty.rfind("i32", 0) == 0 ||
        ty.rfind("i64", 0) == 0 || ty.rfind("u8", 0) == 0 || ty.rfind("u16", 0) == 0 ||
        ty.rfind("u32", 0) == 0 || ty.rfind("u64", 0) == 0) {
        return WValue::integer(0);
    }
    return WValue::nil();
}

inline bool w_truth(const WValue& v) {
    if (v.kind == WValue::Kind::Bool) return v.b;
    throw std::runtime_error("expected `bool`, found `" + w_type_name(v) + "`");
}

inline bool w_json_equal(const WValue& a, const WValue& b) {
    if (a.kind != b.kind) return false;
    switch (a.kind) {
        case WValue::Kind::Nil: return true;
        case WValue::Kind::Bool: return a.b == b.b;
        case WValue::Kind::Int: return a.i == b.i;
        case WValue::Kind::Float: return a.f == b.f;
        case WValue::Kind::Str: return a.s == b.s;
        case WValue::Kind::Array:
            return a.arr->size() == b.arr->size() &&
                std::equal(a.arr->begin(), a.arr->end(), b.arr->begin(), w_json_equal);
        case WValue::Kind::Object:
            if (a.obj->size() != b.obj->size()) return false;
            for (const auto& [key, item] : *a.obj) {
                auto it = b.obj->find(key);
                if (it == b.obj->end() || !w_json_equal(item, it->second)) return false;
            }
            return true;
        default: return false;
    }
}

inline bool w_equal(const WValue& a, const WValue& b) {
    if (a.json_root || b.json_root)
        return a.json_root && b.json_root && w_json_equal(*a.json_root, *b.json_root);
    if (a.kind != b.kind) return a.is_number() && b.is_number() && a.number() == b.number();
    switch (a.kind) {
        case WValue::Kind::Bytes: return a.buf->view() == b.buf->view();
        case WValue::Kind::Nil: return true;
        case WValue::Kind::Bool: return a.b == b.b;
        case WValue::Kind::Int: return a.i == b.i;
        case WValue::Kind::Float: return a.f == b.f;
        case WValue::Kind::Str: return a.s == b.s;
        case WValue::Kind::Array: return a.arr == b.arr;
        case WValue::Kind::Object: return a.obj == b.obj;
    }
    return false;
}

// Convert the low 64 bits without signed overflow or an out-of-range C++17 cast.
inline WValue w_wrapped_int(std::uint64_t bits) {
    return WValue::integer(bits <= INT64_MAX ? static_cast<long long>(bits)
                                             : -1LL - static_cast<long long>(~bits));
}

inline WValue w_bin(char op, const WValue& a, const WValue& b) {
    if (op == '+' && (a.kind == WValue::Kind::Str || b.kind == WValue::Kind::Str)) {
        return WValue::str(w_display(a) + w_display(b));
    }
    if (a.kind == WValue::Kind::Int && b.kind == WValue::Kind::Int) {
        const auto x = static_cast<std::uint64_t>(a.i);
        const auto y = static_cast<std::uint64_t>(b.i);
        switch (op) {
            case '+': return w_wrapped_int(x + y);
            case '-': return w_wrapped_int(x - y);
            case '*': return w_wrapped_int(x * y);
            case '/':
            case '%':
                if (b.i == 0) throw std::runtime_error("division by zero");
                if (a.i == INT64_MIN && b.i == -1) return WValue::integer(op == '/' ? a.i : 0);
                return WValue::integer(op == '/' ? a.i / b.i : a.i % b.i);
            case '<': return WValue::boolean(a.i < b.i);
            case 'l': return WValue::boolean(a.i <= b.i);
            case '>': return WValue::boolean(a.i > b.i);
            case 'g': return WValue::boolean(a.i >= b.i);
            case '=': return WValue::boolean(a.i == b.i);
            case '!': return WValue::boolean(a.i != b.i);
        }
    } else if (a.is_number() && b.is_number()) {
        double x = a.number();
        double y = b.number();
        switch (op) {
            case '+': return WValue::floating(x + y);
            case '-': return WValue::floating(x - y);
            case '*': return WValue::floating(x * y);
            case '/':
                if (y == 0) throw std::runtime_error("division by zero");
                return WValue::floating(x / y);
            case '%':
                if (y == 0) throw std::runtime_error("division by zero");
                return WValue::floating(std::fmod(x, y));
            case '<': return WValue::boolean(x < y);
            case 'l': return WValue::boolean(x <= y);
            case '>': return WValue::boolean(x > y);
            case 'g': return WValue::boolean(x >= y);
            case '=': return WValue::boolean(x == y);
            case '!': return WValue::boolean(x != y);
        }
    }
    if (a.kind == WValue::Kind::Str && b.kind == WValue::Kind::Str) {
        if (op == '=') return WValue::boolean(a.s == b.s);
        if (op == '!') return WValue::boolean(a.s != b.s);
        if (op == '<') return WValue::boolean(a.s < b.s);
        if (op == 'l') return WValue::boolean(a.s <= b.s);
        if (op == '>') return WValue::boolean(a.s > b.s);
        if (op == 'g') return WValue::boolean(a.s >= b.s);
    }
    if (op == '=') return WValue::boolean(w_equal(a, b));
    if (op == '!') return WValue::boolean(!w_equal(a, b));
    throw std::runtime_error("invalid operands for operator");
}

// C++17 sequences aggregate initializers left-to-right, unlike function
// arguments. Capture the first WValue before the second can change its slot.
struct WOperands { WValue left, right; };
inline WValue w_bin_ordered(char op, const WOperands& operands) {
    return w_bin(op, operands.left, operands.right);
}

inline WValue w_neg(const WValue& v) {
    if (v.kind == WValue::Kind::Int) return w_wrapped_int(0ULL - static_cast<std::uint64_t>(v.i));
    if (v.kind == WValue::Kind::Float) return WValue::floating(-v.f);
    throw std::runtime_error("unary `-` requires a number");
}

inline WValue w_not(const WValue& v) { return WValue::boolean(!w_truth(v)); }

inline WValue w_array(std::initializer_list<WValue> items) {
    WValue out = WValue::array();
    for (const auto& item : items) out.arr->push_back(item);
    return out;
}

inline WValue w_concat(std::initializer_list<WValue> items) {
    std::string out;
    for (const auto& item : items) out += w_display(item);
    return WValue::str(out);
}

inline WValue w_to_string(const WValue& v) { return WValue::str(w_display(v)); }

inline WValue w_object(const std::string& name) { return WValue::object(name); }

inline WValue& w_obj_slot(WValue& object, const std::string& name) {
    if (object.kind != WValue::Kind::Object) {
        throw std::runtime_error("value is not an object");
    }
    return (*object.obj)[name];
}

inline WValue w_field(const WValue& object, const std::string& name) {
    if (object.kind != WValue::Kind::Object) {
        throw std::runtime_error("cannot read field `" + name + "` from `" + w_type_name(object) + "`");
    }
    auto it = object.obj->find(name);
    if (it == object.obj->end()) throw std::runtime_error("object has no field `" + name + "`");
    return it->second;
}

inline void w_field_set(WValue& object, const std::string& name, WValue value) {
    if (object.kind != WValue::Kind::Object) {
        throw std::runtime_error("cannot assign a field of `" + w_type_name(object) + "`");
    }
    (*object.obj)[name] = std::move(value);
}

/// Class -> readonly field names, populated by generated code.
inline std::map<std::string, std::map<std::string, bool>>& w_readonly_table() {
    static std::map<std::string, std::map<std::string, bool>> table;
    return table;
}

// A nested receiver (e.g. ctx.stats) is a temporary handle. We mutate its
// shared field map, not the handle; binding an rvalue to WValue& is not C++17.
inline void w_field_set_checked(const WValue& object, const std::string& name, WValue value) {
    if (object.kind != WValue::Kind::Object) {
        throw std::runtime_error("cannot assign a field of `" + w_type_name(object) + "`");
    }
    auto cls = w_readonly_table().find(object.cls);
    if (cls != w_readonly_table().end() && cls->second.count(name)) {
        throw std::runtime_error("field `" + name + "` is readonly");
    }
    (*object.obj)[name] = std::move(value);
}

struct WJsonSegment { bool index; size_t at; std::string key; };

inline std::vector<WJsonSegment> w_json_path(const std::string& path) {
    std::vector<WJsonSegment> parts;
    for (size_t i = 0; i < path.size();) {
        if (path[i] == '.') { ++i; continue; }
        const bool bracket = path[i] == '[';
        if (bracket) ++i;
        const auto start = i;
        while (i < path.size() && (bracket ? path[i] != ']' : path[i] != '.' && path[i] != '[')) ++i;
        std::string key = path.substr(start, i - start);
        if (bracket && i < path.size()) ++i;
        if (bracket || i == path.size()) {
            if (bracket) {
                const auto head = key.find_first_not_of(" \n\r\t\f\v");
                if (head == std::string::npos) continue;
                key = key.substr(head, key.find_last_not_of(" \n\r\t\f\v") - head + 1);
            }
            size_t first = !key.empty() && key[0] == '+' ? 1 : 0;
            if (key.size() > first && key.find_first_not_of("0123456789", first) == std::string::npos) {
                try {
                    parts.push_back({true, static_cast<size_t>(std::stoull(key)), {}});
                    continue;
                } catch (const std::out_of_range&) {}
            }
            if (bracket) continue;
        }
        parts.push_back({false, 0, std::move(key)});
    }
    return parts;
}

inline WValue w_json_snapshot(const WValue& value) {
    if (value.kind == WValue::Kind::Array) {
        auto result = WValue::array();
        result.arr->reserve(value.arr->size());
        for (const auto& item : *value.arr) result.arr->push_back(w_json_snapshot(item));
        return result;
    }
    if (value.kind == WValue::Kind::Object) {
        auto result = WValue::object("Json");
        for (const auto& [key, item] : *value.obj) result.obj->emplace(key, w_json_snapshot(item));
        return result;
    }
    return value;
}

inline void w_json_set(WValue& root, const std::string& path, const WValue& source) {
    const auto parts = w_json_path(path);
    if (parts.size() > 128) throw std::runtime_error("json set path too deep");
    size_t budget = 1048576;
    const WValue* existing = &root;
    for (const auto& part : parts) {
        if (part.index) {
            const size_t n = existing && existing->kind == WValue::Kind::Array ? existing->arr->size() : 0;
            if (part.at >= n) {
                const size_t gap = part.at - n;
                if (gap >= budget) throw std::runtime_error("json set array growth limit exceeded");
                budget -= gap + 1;
                existing = nullptr;
            } else existing = &existing->arr->at(part.at);
        } else if (existing && existing->kind == WValue::Kind::Object) {
            const auto it = existing->obj->find(part.key);
            existing = it == existing->obj->end() ? nullptr : &it->second;
        } else existing = nullptr;
    }
    auto snapshot = w_json_snapshot(source);
    WValue* dst = &root;
    for (const auto& part : parts) {
        if (part.index) {
            if (dst->kind != WValue::Kind::Array) *dst = WValue::array();
            if (dst->arr->size() <= part.at) dst->arr->resize(part.at + 1);
            dst = &dst->arr->at(part.at);
        } else {
            if (dst->kind != WValue::Kind::Object) *dst = WValue::object("Json");
            dst = &(*dst->obj)[part.key];
        }
    }
    *dst = std::move(snapshot);
}

inline bool w_json_lookup(const WValue& root, const std::string& path, WValue& out, bool remove = false) {
    const auto parts = w_json_path(path);
    if (remove && parts.empty()) throw std::runtime_error("cannot remove the root json value");
    WValue current = root;
    for (size_t i = 0; i < parts.size(); ++i) {
        const auto& part = parts[i];
        const bool erase = remove && i + 1 == parts.size();
        if (part.index) {
            if (current.kind != WValue::Kind::Array) {
                if (erase) throw std::runtime_error("json path parent is not an array");
                return false;
            }
            if (part.at >= current.arr->size()) {
                if (erase) throw std::runtime_error("json array index out of bounds");
                return false;
            }
            if (erase) { current.arr->erase(current.arr->begin() + part.at); return true; }
            current = (*current.arr)[part.at];
        } else {
            if (current.kind != WValue::Kind::Object) {
                if (erase) throw std::runtime_error("json path parent is not an object");
                return false;
            }
            if (erase) { current.obj->erase(part.key); return true; }
            auto it = current.obj->find(part.key);
            if (it == current.obj->end()) return false;
            current = it->second;
        }
    }
    out = current;
    return true;
}

inline long long w_as_int(const WValue& v) {
    if (v.kind == WValue::Kind::Int) return v.i;
    if (v.kind == WValue::Kind::Float) return static_cast<long long>(v.f);
    if (v.kind == WValue::Kind::Bool) return v.b ? 1 : 0;
    if (v.kind == WValue::Kind::Str) {
        try { return std::stoll(v.s); } catch (...) { return 0; }
    }
    return 0;
}

inline double w_as_double(const WValue& v) {
    if (v.kind == WValue::Kind::Float) return v.f;
    if (v.kind == WValue::Kind::Int) return static_cast<double>(v.i);
    if (v.kind == WValue::Kind::Bool) return v.b ? 1.0 : 0.0;
    if (v.kind == WValue::Kind::Str) {
        try { return std::stod(v.s); } catch (...) { return 0.0; }
    }
    return 0.0;
}

// Wang string offsets are Unicode scalar positions, not UTF-8 byte offsets.
inline long long w_char_count(std::string_view s) {
    long long count = 0;
    for (unsigned char c : s) if ((c & 0xc0) != 0x80) ++count;
    return count;
}

inline size_t w_advance_chars(std::string_view s, size_t pos, long long count) {
    for (; count > 0; --count) {
        if (pos >= s.size()) return std::string_view::npos;
        do { ++pos; } while (pos < s.size() && (s[pos] & 0xc0) == 0x80);
    }
    return pos;
}

inline WValue w_index(const WValue& base, const WValue& index) {
    long long at = w_as_int(index);
    if (base.kind == WValue::Kind::Bytes) {
        if (at < 0 || static_cast<size_t>(at) >= base.buf->length)
            throw std::runtime_error("byte[] index out of bounds");
        return WValue::integer(static_cast<unsigned char>(base.buf->data()[at]));
    }
    if (base.kind == WValue::Kind::Array) {
        if (at < 0 || static_cast<size_t>(at) >= base.arr->size()) {
            throw std::runtime_error("array index out of bounds");
        }
        return (*base.arr)[static_cast<size_t>(at)];
    }
    if (base.kind == WValue::Kind::Str) {
        size_t begin = w_advance_chars(base.s, 0, at);
        if (at < 0 || begin >= base.s.size()) {
            throw std::runtime_error("string index out of bounds");
        }
        return WValue::str(base.s.substr(begin, w_advance_chars(base.s, begin, 1) - begin));
    }
    throw std::runtime_error("cannot index `" + w_type_name(base) + "`");
}

inline void w_index_set(const WValue& base, const WValue& index, WValue value) {
    long long at = w_as_int(index);
    if (base.kind == WValue::Kind::Bytes) {
        if (at < 0 || static_cast<size_t>(at) >= base.buf->length)
            throw std::runtime_error("byte[] index out of bounds");
        base.buf->data()[at] = static_cast<char>(static_cast<unsigned char>(w_as_int(value)));
        return;
    }
    if (base.kind != WValue::Kind::Array) {
        throw std::runtime_error("cannot index-assign `" + w_type_name(base) + "`");
    }
    if (at < 0 || static_cast<size_t>(at) >= base.arr->size()) {
        throw std::runtime_error("array index out of bounds");
    }
    (*base.arr)[static_cast<size_t>(at)] = std::move(value);
}

inline WValue w_cast(const WValue& v, const std::string& ty) {
    if (ty == "bool") {
        if (v.kind == WValue::Kind::Bool) return v;
        if (v.is_number()) return WValue::boolean(v.number() != 0);
        if (v.kind == WValue::Kind::Str) return WValue::boolean(v.s == "true");
        return WValue::boolean(false);
    }
    if (ty == "float" || ty == "f32" || ty == "f64" || ty == "float32" || ty == "float64") {
        return WValue::floating(w_as_double(v));
    }
    if (ty == "string") return WValue::str(w_display(v));
    if (ty == "int" || ty == "i8" || ty == "i16" || ty == "i32" || ty == "i64" ||
        ty == "int8" || ty == "int16" || ty == "int32" || ty == "int64" || ty == "rune") {
        long long n = w_as_int(v);
        if (ty == "i8" || ty == "int8") n = static_cast<int8_t>(n);
        else if (ty == "i16" || ty == "int16") n = static_cast<int16_t>(n);
        else if (ty == "i32" || ty == "int32" || ty == "rune") n = static_cast<int32_t>(n);
        return WValue::integer(n);
    }
    if (ty == "uint" || ty == "u8" || ty == "u16" || ty == "u32" || ty == "u64" ||
        ty == "uint8" || ty == "uint16" || ty == "uint32" || ty == "uint64" || ty == "byte") {
        unsigned long long n = static_cast<unsigned long long>(w_as_int(v));
        if (ty == "u8" || ty == "uint8" || ty == "byte") n = static_cast<uint8_t>(n);
        else if (ty == "u16" || ty == "uint16") n = static_cast<uint16_t>(n);
        else if (ty == "u32" || ty == "uint32") n = static_cast<uint32_t>(n);
        return WValue::integer(static_cast<long long>(n));
    }
    return v;
}

inline WValue w_cast_fail(const WValue& v, const std::string& ty) {
    throw std::runtime_error("cannot cast `any` holding `" + w_display(v) + "` to `" + ty + "`");
}

inline WValue w_cast_checked(const WValue& v, const std::string& ty) {
    if (ty == "bool") {
        if (v.kind == WValue::Kind::Bool) return v;
        return w_cast_fail(v, ty);
    }
    if (ty == "string") {
        if (v.kind == WValue::Kind::Str) return v;
        return w_cast_fail(v, ty);
    }
    if (ty == "float" || ty == "f32" || ty == "f64" || ty == "float32" || ty == "float64") {
        if (v.kind == WValue::Kind::Float) return v;
        return w_cast_fail(v, ty);
    }
    if (ty == "int" || ty == "i8" || ty == "i16" || ty == "i32" || ty == "i64" ||
        ty == "int8" || ty == "int16" || ty == "int32" || ty == "int64" || ty == "rune" ||
        ty == "uint" || ty == "u8" || ty == "u16" || ty == "u32" || ty == "u64" ||
        ty == "uint8" || ty == "uint16" || ty == "uint32" || ty == "uint64" || ty == "byte") {
        if (v.kind != WValue::Kind::Int) return w_cast_fail(v, ty);
        return w_cast(v, ty);
    }
    if (ty == "array" || ty == "List" || ty == "ReadOnlyList") {
        if (v.kind == WValue::Kind::Array) return v;
        return w_cast_fail(v, ty);
    }
    if (ty == "Map" || ty == "ReadOnlyMap") {
        if (v.kind == WValue::Kind::Object && v.cls == "Map") return v;
        return w_cast_fail(v, ty);
    }
    if (ty == "Set" || ty == "ReadOnlySet") {
        if (v.kind == WValue::Kind::Array && v.cls == "Set") return v;
        return w_cast_fail(v, ty);
    }
    if (ty == "Queue") {
        if (v.kind == WValue::Kind::Array && v.cls == "Queue") return v;
        return w_cast_fail(v, ty);
    }
    if (ty == "json" || ty == "Json") return v;
    return v;
}

inline WValue w_cast_object(const WValue& v, const std::string& cls) {
    if (v.kind == WValue::Kind::Object && v.cls == cls) return v;
    return w_cast_fail(v, cls);
}

inline WValue w_cast_interface(
    const WValue& v,
    const std::string& interface_name,
    std::initializer_list<const char*> classes
) {
    if (v.kind == WValue::Kind::Object) {
        for (const char* cls : classes) {
            if (v.cls == cls) return v;
        }
    }
    return w_cast_fail(v, interface_name);
}

// ---- Channels, tasks and cooperative cancellation -------------------------
// AOT uses the same value model as the interpreter: Channel/Task/Cancellation
// are heap objects with a registry id. Payloads are copied WValue handles.
struct WCancelled {};

inline thread_local std::shared_ptr<std::atomic<bool>> w_task_cancel_flag;

inline void w_cancel_check() {
    if (w_task_cancel_flag && w_task_cancel_flag->load(std::memory_order_acquire)) {
        throw WCancelled{};
    }
}

inline void w_spawn(std::function<void()> fn);

struct WChannelState {
    std::mutex mu;
    std::condition_variable cv;
    std::deque<WValue> queue;
    size_t capacity = 1;
    bool closed = false;
};

inline std::mutex& w_channel_registry_mu() {
    static std::mutex mu;
    return mu;
}

inline std::map<long long, std::shared_ptr<WChannelState>>& w_channel_registry() {
    static std::map<long long, std::shared_ptr<WChannelState>> table;
    return table;
}

inline long long w_next_channel_id() {
    static std::atomic<long long> next{1};
    return next.fetch_add(1, std::memory_order_relaxed);
}

inline long long w_object_int_field(const WValue& v, const char* field) {
    if (v.kind != WValue::Kind::Object || !v.obj) return 0;
    auto it = v.obj->find(field);
    if (it == v.obj->end()) return 0;
    return w_as_int(it->second);
}

inline std::shared_ptr<WChannelState> w_channel_state(const WValue& v) {
    long long id = w_object_int_field(v, "id");
    std::lock_guard<std::mutex> lock(w_channel_registry_mu());
    auto it = w_channel_registry().find(id);
    if (it == w_channel_registry().end()) {
        throw std::runtime_error("channel handle is no longer registered");
    }
    return it->second;
}

inline WValue w_channel_new(long long capacity) {
    if (capacity < 1) capacity = 1;
    if (capacity > 1000000) capacity = 1000000;
    auto state = std::make_shared<WChannelState>();
    state->capacity = static_cast<size_t>(capacity);
    long long id = w_next_channel_id();
    {
        std::lock_guard<std::mutex> lock(w_channel_registry_mu());
        w_channel_registry()[id] = state;
    }
    WValue out = WValue::object("Channel");
    (*out.obj)["id"] = WValue::integer(id);
    (*out.obj)["capacity"] = WValue::integer(capacity);
    return out;
}

inline bool w_channel_ready(const WValue& v) {
    auto state = w_channel_state(v);
    std::lock_guard<std::mutex> lock(state->mu);
    return !state->queue.empty() || state->closed;
}

inline WValue w_channel_send(const WValue& v, WValue value, bool blocking) {
    auto state = w_channel_state(v);
    std::unique_lock<std::mutex> lock(state->mu);
    if (!blocking && (state->closed || state->queue.size() >= state->capacity)) {
        return WValue::boolean(false);
    }
    while (state->queue.size() >= state->capacity) {
        if (state->closed) throw std::runtime_error("send on closed channel");
        w_cancel_check();
        state->cv.wait_for(lock, std::chrono::milliseconds(5));
    }
    if (state->closed) throw std::runtime_error("send on closed channel");
    state->queue.push_back(std::move(value));
    state->cv.notify_all();
    return WValue::boolean(true);
}

inline WValue w_channel_receive(const WValue& v, bool blocking, bool has_fallback, WValue fallback) {
    auto state = w_channel_state(v);
    std::unique_lock<std::mutex> lock(state->mu);
    while (state->queue.empty()) {
        if (!blocking) {
            if (has_fallback) return fallback;
            return WValue::nil();
        }
        if (state->closed) {
            if (has_fallback) return fallback;
            throw std::runtime_error("receive from closed channel");
        }
        w_cancel_check();
        state->cv.wait_for(lock, std::chrono::milliseconds(5));
    }
    WValue out = std::move(state->queue.front());
    state->queue.pop_front();
    state->cv.notify_all();
    return out;
}

inline std::mutex& w_token_registry_mu() {
    static std::mutex mu;
    return mu;
}

inline std::map<long long, std::shared_ptr<std::atomic<bool>>>& w_token_registry() {
    static std::map<long long, std::shared_ptr<std::atomic<bool>>> table;
    return table;
}

inline WValue w_token_new() {
    static std::atomic<long long> next{1};
    long long id = next.fetch_add(1, std::memory_order_relaxed);
    auto flag = std::make_shared<std::atomic<bool>>(false);
    {
        std::lock_guard<std::mutex> lock(w_token_registry_mu());
        w_token_registry()[id] = flag;
    }
    WValue out = WValue::object("CancellationToken");
    (*out.obj)["id"] = WValue::integer(id);
    return out;
}

inline std::shared_ptr<std::atomic<bool>> w_token_flag(const WValue& v) {
    long long id = w_object_int_field(v, "id");
    std::lock_guard<std::mutex> lock(w_token_registry_mu());
    auto it = w_token_registry().find(id);
    if (it == w_token_registry().end()) {
        throw std::runtime_error("cancellation token handle is no longer registered");
    }
    return it->second;
}

struct WTaskState {
    std::mutex mu;
    std::condition_variable cv;
    bool done = false;
    bool cancelled = false;
    std::shared_ptr<std::atomic<bool>> flag =
        std::make_shared<std::atomic<bool>>(false);
};

inline std::mutex& w_task_registry_mu() {
    static std::mutex mu;
    return mu;
}

inline std::map<long long, std::shared_ptr<WTaskState>>& w_task_registry() {
    static std::map<long long, std::shared_ptr<WTaskState>> table;
    return table;
}

inline std::shared_ptr<WTaskState> w_task_state(const WValue& v) {
    long long id = w_object_int_field(v, "id");
    std::lock_guard<std::mutex> lock(w_task_registry_mu());
    auto it = w_task_registry().find(id);
    if (it == w_task_registry().end()) {
        throw std::runtime_error("task handle is no longer registered");
    }
    return it->second;
}

inline WValue w_task_new(const std::shared_ptr<WTaskState>& state) {
    static std::atomic<long long> next{1};
    long long id = next.fetch_add(1, std::memory_order_relaxed);
    {
        std::lock_guard<std::mutex> lock(w_task_registry_mu());
        w_task_registry()[id] = state;
    }
    WValue out = WValue::object("Task");
    (*out.obj)["id"] = WValue::integer(id);
    return out;
}

inline WValue w_task_launch(std::function<void()> fn);
inline WValue w_task_launch_with(WValue token, std::function<void()> fn);

inline bool w_valid_utf8(std::string_view bytes) {
    size_t pos = 0;
    while (pos < bytes.size()) {
        const unsigned char c = bytes[pos++];
        if (c < 128) continue;
        if (c < 0xc2 || c > 0xf4) return false;
        int n = c < 0xe0 ? 1 : c < 0xf0 ? 2 : 3;
        if (bytes.size() - pos < static_cast<size_t>(n)) return false;
        const unsigned char next = bytes[pos];
        if ((c == 0xe0 && next < 0xa0) || (c == 0xed && next >= 0xa0) ||
            (c == 0xf0 && next < 0x90) || (c == 0xf4 && next >= 0x90)) return false;
        while (n--) if ((bytes[pos++] & 0xc0) != 0x80) return false;
    }
    return true;
}

inline WValue w_method(const WValue& recv, const std::string& name, WArgs args) {
    if (recv.kind == WValue::Kind::Str && name == "AsBytes") return WValue::bytes(recv.s);
    if (recv.kind == WValue::Kind::Bytes) {
        const auto& b = *recv.buf;
        if (name == "Len") return WValue::integer(b.length);
        if (name == "Get") return w_index(recv, args[0]);
        if (name == "Set") { w_index_set(recv, args[0], args[1]); return WValue::nil(); }
        if (name == "AsString") {
            if (!w_valid_utf8(b.view())) throw std::runtime_error("bytes.as_string: invalid UTF-8");
            return WValue::str(std::string(b.view()));
        }
        if (name == "Sub" || name == "Slice" || name == "View") {
            const long long lo = name == "View" ? 0 : w_as_int(args[0]);
            const long long hi = name == "View" ? static_cast<long long>(b.length) : w_as_int(args[1]);
            if (lo < 0 || hi < lo || static_cast<size_t>(hi) > b.length)
                throw std::runtime_error("byte[] slice out of bounds");
            if (name == "Slice") return WValue::bytes(std::string(b.data() + lo, hi - lo));
            WValue v = recv;
            v.cls = "memview";
            v.buf = std::make_shared<WByteWindow>(WByteWindow{b.storage,
                b.offset + static_cast<size_t>(lo), static_cast<size_t>(hi - lo)});
            return v;
        }
    }
    if (recv.kind == WValue::Kind::Object && recv.cls == "Channel") {
        auto state = w_channel_state(recv);
        if (name == "Send" || name == "SendBlocking") {
            return w_channel_send(recv, args.empty() ? WValue::nil() : args[0], true);
        }
        if (name == "TrySend") {
            return w_channel_send(recv, args.empty() ? WValue::nil() : args[0], false);
        }
        if (name == "Receive" || name == "Recv") {
            return w_channel_receive(recv, true, false, WValue::nil());
        }
        if (name == "TryReceive" || name == "TryRecv") {
            return w_channel_receive(recv, false, false, WValue::nil());
        }
        if (name == "ReceiveOr") {
            return w_channel_receive(recv, false, true, args.empty() ? WValue::nil() : args[0]);
        }
        if (name == "Close") {
            std::lock_guard<std::mutex> lock(state->mu);
            state->closed = true;
            state->cv.notify_all();
            return WValue::nil();
        }
        if (name == "IsClosed" || name == "IsClosedForSend" || name == "IsClosedForReceive") {
            std::lock_guard<std::mutex> lock(state->mu);
            return WValue::boolean(state->closed);
        }
        if (name == "Len" || name == "Size") {
            std::lock_guard<std::mutex> lock(state->mu);
            return WValue::integer(static_cast<long long>(state->queue.size()));
        }
        if (name == "Capacity") {
            return WValue::integer(static_cast<long long>(state->capacity));
        }
    }
    if (recv.kind == WValue::Kind::Object && recv.cls == "Task") {
        auto state = w_task_state(recv);
        if (name == "Cancel") {
            bool was = state->flag->exchange(true, std::memory_order_acq_rel);
            return WValue::boolean(!was);
        }
        if (name == "Join" || name == "Await") {
            std::unique_lock<std::mutex> lock(state->mu);
            state->cv.wait(lock, [&state]() { return state->done; });
            return WValue::boolean(!state->cancelled);
        }
        if (name == "IsDone" || name == "IsCompleted" || name == "IsCancelled") {
            std::lock_guard<std::mutex> lock(state->mu);
            if (name == "IsDone") return WValue::boolean(state->done);
            if (name == "IsCancelled") {
                return WValue::boolean(state->cancelled ||
                    state->flag->load(std::memory_order_acquire));
            }
            return WValue::boolean(state->done && !state->cancelled);
        }
    }
    if (recv.kind == WValue::Kind::Object && recv.cls == "CancellationToken") {
        auto flag = w_token_flag(recv);
        if (name == "Cancel") {
            bool was = flag->exchange(true, std::memory_order_acq_rel);
            return WValue::boolean(!was);
        }
        if (name == "IsCancelled") {
            return WValue::boolean(flag->load(std::memory_order_acquire));
        }
        if (name == "check") {
            if (flag->load(std::memory_order_acquire)) throw WCancelled{};
            return WValue::nil();
        }
    }
    if (recv.kind == WValue::Kind::Array) {
        if (recv.cls == "Set") {
            if (name == "Len") return WValue::integer(static_cast<long long>(recv.arr->size()));
            if (name == "Add") {
                WValue value = args.empty() ? WValue::nil() : args[0];
                for (const auto& item : *recv.arr) if (w_equal(item, value)) return WValue::boolean(false);
                recv.arr->push_back(value);
                return WValue::boolean(true);
            }
            if (name == "Has") {
                for (const auto& item : *recv.arr) if (w_equal(item, args[0])) return WValue::boolean(true);
                return WValue::boolean(false);
            }
            if (name == "Remove") {
                for (auto it = recv.arr->begin(); it != recv.arr->end(); ++it) {
                    if (w_equal(*it, args[0])) { recv.arr->erase(it); return WValue::boolean(true); }
                }
                return WValue::boolean(false);
            }
            if (name == "Clear") { recv.arr->clear(); return WValue::nil(); }
            if (name == "Values") {
                WValue snapshot = WValue::array();
                *snapshot.arr = *recv.arr;
                return snapshot;
            }
        }
        if (recv.cls == "Queue") {
            if (name == "Len") return WValue::integer(static_cast<long long>(recv.arr->size()));
            if (name == "Push" || name == "Enqueue") {
                recv.arr->push_back(args.empty() ? WValue::nil() : args[0]);
                return WValue::nil();
            }
            if (name == "Pop" || name == "Dequeue") {
                if (recv.arr->empty()) throw std::runtime_error("pop from empty queue");
                WValue out = recv.arr->front();
                recv.arr->erase(recv.arr->begin());
                return out;
            }
            if (name == "Peek") {
                if (recv.arr->empty()) throw std::runtime_error("peek from empty queue");
                return recv.arr->front();
            }
            if (name == "Clear") { recv.arr->clear(); return WValue::nil(); }
        }
        if (name == "Len") return WValue::integer(static_cast<long long>(recv.arr->size()));
        if (name == "Count" && args.empty()) return WValue::integer(static_cast<long long>(recv.arr->size()));
        if (name == "First" && args.empty()) {
            if (recv.arr->empty()) throw std::runtime_error("`first` on an empty list");
            return recv.arr->front();
        }
        if (name == "Push" || name == "Enqueue") {
            recv.arr->push_back(args.empty() ? WValue::nil() : args[0]);
            return WValue::nil();
        }
        if (name == "Pop" || name == "Dequeue") {
            if (recv.arr->empty()) throw std::runtime_error("pop from empty list");
            WValue out = recv.arr->back();
            recv.arr->pop_back();
            return out;
        }
        if (name == "Peek") {
            if (recv.arr->empty()) throw std::runtime_error("peek from empty queue");
            return recv.arr->front();
        }
        if (name == "Get") {
            long long at = w_as_int(args[0]);
            if (at < 0 || static_cast<size_t>(at) >= recv.arr->size()) {
                throw std::runtime_error("get index out of bounds");
            }
            return (*recv.arr)[static_cast<size_t>(at)];
        }
        if (name == "Set") {
            long long at = w_as_int(args[0]);
            if (at < 0 || static_cast<size_t>(at) >= recv.arr->size()) {
                throw std::runtime_error("set index out of bounds");
            }
            (*recv.arr)[static_cast<size_t>(at)] = args[1];
            return WValue::nil();
        }
        if (name == "Insert") {
            long long at = w_as_int(args[0]);
            if (at < 0 || static_cast<size_t>(at) > recv.arr->size()) {
                throw std::runtime_error("insert index out of bounds");
            }
            recv.arr->insert(recv.arr->begin() + at, args[1]);
            return WValue::nil();
        }
        if (name == "Remove") {
            long long at = w_as_int(args[0]);
            if (at < 0 || static_cast<size_t>(at) >= recv.arr->size()) {
                throw std::runtime_error("remove index out of bounds");
            }
            WValue out = (*recv.arr)[static_cast<size_t>(at)];
            recv.arr->erase(recv.arr->begin() + at);
            return out;
        }
        if (name == "Clear") { recv.arr->clear(); return WValue::nil(); }
        if (name == "Contains") {
            for (const auto& item : *recv.arr) if (w_equal(item, args[0])) return WValue::boolean(true);
            return WValue::boolean(false);
        }
        if (name == "Join") {
            std::string out;
            std::string sep = args.empty() ? "" : w_display(args[0]);
            for (size_t n = 0; n < recv.arr->size(); ++n) {
                if (n) out += sep;
                out += w_display((*recv.arr)[n]);
            }
            return WValue::str(out);
        }
    }
    if (recv.kind == WValue::Kind::Object && recv.cls == "Map") {
        auto& map = *recv.obj;
        if (name == "Len") return WValue::integer(static_cast<long long>(map.size()));
        if (name == "Set" || name == "Put") {
            const auto key = w_display(args[0]);
            if (!map.count(key)) recv.arr->push_back(args[0]);
            map[key] = args[1];
            return WValue::nil();
        }
        if (name == "Get" || name == "GetOr") {
            auto it = map.find(w_display(args[0]));
            if (it != map.end()) return it->second;
            if (name == "GetOr") return args[1];
            throw std::runtime_error("map has no key `" + w_display(args[0]) + "`");
        }
        if (name == "Has") return WValue::boolean(map.count(w_display(args[0])) != 0);
        if (name == "Remove") {
            auto it = map.find(w_display(args[0]));
            if (it == map.end()) throw std::runtime_error("map has no key");
            WValue out = it->second;
            for (auto entry = recv.arr->begin(); entry != recv.arr->end(); ++entry) {
                if (w_display(*entry) == it->first) {
                    recv.arr->erase(entry);
                    break;
                }
            }
            map.erase(it);
            return out;
        }
        if (name == "Clear") { map.clear(); recv.arr->clear(); return WValue::nil(); }
        if (name == "Keys" || name == "Values") {
            WValue out = WValue::array();
            for (const auto& key : *recv.arr) {
                out.arr->push_back(name == "Keys" ? key : map.at(w_display(key)));
            }
            return out;
        }
    }
    if (recv.kind == WValue::Kind::Str) {
        const std::string& s = recv.s;
        if (name == "Len") return WValue::integer(w_char_count(s));
        if (name == "Contains") return WValue::boolean(s.find(w_display(args[0])) != std::string::npos);
        if (name == "StartsWith") return WValue::boolean(s.rfind(w_display(args[0]), 0) == 0);
        if (name == "EndsWith") {
            std::string suffix = w_display(args[0]);
            return WValue::boolean(s.size() >= suffix.size() &&
                s.compare(s.size() - suffix.size(), suffix.size(), suffix) == 0);
        }
        if (name == "Substr") {
            long long start = w_as_int(args[0]);
            long long len = w_as_int(args[1]);
            if (start < 0 || len < 0) throw std::runtime_error("substr start and length must be non-negative");
            size_t begin = w_advance_chars(s, 0, start);
            if (begin == std::string::npos) throw std::runtime_error("substr start is out of bounds");
            size_t end = w_advance_chars(s, begin, len);
            return WValue::str(s.substr(begin, end == std::string::npos ? end : end - begin));
        }
        if (name == "Split") {
            std::string sep = w_display(args[0]);
            WValue out = WValue::array();
            if (sep.empty()) {
                for (size_t pos = 0; pos < s.size();) {
                    size_t next = w_advance_chars(s, pos, 1);
                    out.arr->push_back(WValue::str(s.substr(pos, next - pos)));
                    pos = next;
                }
                return out;
            }
            size_t at = 0;
            while (true) {
                size_t next = s.find(sep, at);
                if (next == std::string::npos) {
                    out.arr->push_back(WValue::str(s.substr(at)));
                    break;
                }
                out.arr->push_back(WValue::str(s.substr(at, next - at)));
                at = next + sep.size();
            }
            return out;
        }
        if (name == "Trim") {
            size_t begin = s.find_first_not_of(" \t\r\n");
            size_t end = s.find_last_not_of(" \t\r\n");
            if (begin == std::string::npos) return WValue::str("");
            return WValue::str(s.substr(begin, end - begin + 1));
        }
        if (name == "ToUpper") {
            std::string out = s;
            std::transform(out.begin(), out.end(), out.begin(), [](unsigned char c) { return std::toupper(c); });
            return WValue::str(out);
        }
        if (name == "ToLower") {
            std::string out = s;
            std::transform(out.begin(), out.end(), out.begin(), [](unsigned char c) { return std::tolower(c); });
            return WValue::str(out);
        }
        if (name == "ToInt" || name == "ToI64") return WValue::integer(w_as_int(recv));
        if (name == "ToF64") return WValue::floating(w_as_double(recv));
        if (name == "Replace") {
            std::string from = w_display(args[0]);
            std::string to = w_display(args[1]);
            std::string out;
            if (from.empty()) {
                for (char ch : s) {
                    if ((ch & 0xc0) != 0x80) out += to;
                    out += ch;
                }
                out += to;
            } else {
                size_t start = 0, at;
                while ((at = s.find(from, start)) != std::string::npos) {
                    out.append(s, start, at - start);
                    out += to;
                    start = at + from.size();
                }
                out.append(s, start);
            }
            return WValue::str(out);
        }
        if (name == "IndexOf") {
            size_t at = s.find(w_display(args[0]));
            return WValue::integer(at == std::string::npos ? -1 : w_char_count(std::string_view(s).substr(0, at)));
        }
    }
    throw std::runtime_error("type `" + w_type_name(recv) + "` has no method `" + name + "`");
}

/* Raw byte write to stdout(1)/stderr(2). Bypasses the C++ iostream / C
 * stdio text mode so a literal `\n` reaches the pipe/console as LF instead
 * of being translated to CRLF on Windows, matching the interpreter output.
 */
inline bool w_write_raw(int fd, const std::string& text) {
    size_t offset = 0;
    while (offset < text.size()) {
        const auto count = std::min<size_t>(text.size() - offset, 1u << 20);
#ifdef _WIN32
        HANDLE h = GetStdHandle(fd == 2 ? STD_ERROR_HANDLE : STD_OUTPUT_HANDLE);
        DWORD written = 0;
        if (!WriteFile(h, text.data() + offset, static_cast<DWORD>(count), &written, nullptr)) return false;
#else
        auto written = write(fd, text.data() + offset, count);
        if (written < 0 && errno == EINTR) continue;
#endif
        if (written <= 0) return false;
        offset += static_cast<size_t>(written);
    }
    return true;
}

inline void w_print_text(const std::string& text) { w_write_raw(1, text); }
inline void w_eprint_text(const std::string& text) { w_write_raw(2, text); }

inline WValue w_args_array();

inline std::string w_json_escape(const std::string& text) {
    std::string out;
    for (char c : text) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            case '\b': out += "\\b"; break;
            case '\f': out += "\\f"; break;
            default:
                if (static_cast<unsigned char>(c) < 32) {
                    static constexpr char digits[] = "0123456789abcdef";
                    out += "\\u00";
                    out += digits[c >> 4];
                    out += digits[c & 15];
                } else out += c;
        }
    }
    return out;
}

inline std::string w_json_write(const WValue& v, int indent, int depth) {
    auto pad = [&](int n) { return std::string(static_cast<size_t>(n), ' '); };
    switch (v.kind) {
        case WValue::Kind::Bytes: throw std::runtime_error("bytes require explicit encoding before JSON");
        case WValue::Kind::Nil: return "null";
        case WValue::Kind::Bool: return v.b ? "true" : "false";
        case WValue::Kind::Int: return std::to_string(v.i);
        case WValue::Kind::Float: return w_float_text(v.f);
        case WValue::Kind::Str: return "\"" + w_json_escape(v.s) + "\"";
        case WValue::Kind::Array: {
            std::string out = "[";
            for (size_t n = 0; n < v.arr->size(); ++n) {
                if (n) out += ",";
                if (indent > 0) out += "\n" + pad(indent * (depth + 1));
                out += w_json_write((*v.arr)[n], indent, depth + 1);
            }
            if (indent > 0 && !v.arr->empty()) out += "\n" + pad(indent * depth);
            return out + "]";
        }
        case WValue::Kind::Object: {
            std::string out = "{";
            bool first = true;
            for (const auto& [key, value] : *v.obj) {
                if (!first) out += ",";
                first = false;
                if (indent > 0) out += "\n" + pad(indent * (depth + 1));
                out += "\"" + w_json_escape(key) + "\":" + (indent > 0 ? " " : "") +
                       w_json_write(value, indent, depth + 1);
            }
            if (indent > 0 && !v.obj->empty()) out += "\n" + pad(indent * depth);
            return out + "}";
        }
    }
    return "null";
}

class WJsonParser {
  public:
    explicit WJsonParser(const std::string& text) : text_(text) {}
    WValue parse() {
        skip();
        if (!w_valid_utf8(text_)) throw std::runtime_error("invalid json: invalid UTF-8");
        WValue out = value(0);
        skip();
        if (pos_ != text_.size()) throw std::runtime_error("invalid json: trailing input");
        return out;
    }

  private:
    const std::string& text_;
    size_t pos_ = 0;

    void skip() {
        while (peek() == ' ' || peek() == '\r' || peek() == '\n' || peek() == '\t') ++pos_;
    }
    char peek() const { return pos_ < text_.size() ? text_[pos_] : '\0'; }
    char take() {
        if (pos_ >= text_.size()) throw std::runtime_error("unexpected end of JSON");
        return text_[pos_++];
    }
    void expect(char c) {
        skip();
        if (take() != c) throw std::runtime_error(std::string("expected `") + c + "` in JSON");
    }
    WValue value(unsigned depth) {
        skip();
        char c = peek();
        if (depth >= 127 && (c == '{' || c == '['))
            throw std::runtime_error("invalid json: recursion limit exceeded");
        if (c == '{') return object(depth + 1);
        if (c == '[') return array(depth + 1);
        if (c == '"') return WValue::str(string());
        if (c == 't') { literal("true"); return WValue::boolean(true); }
        if (c == 'f') { literal("false"); return WValue::boolean(false); }
        if (c == 'n') { literal("null"); return WValue::nil(); }
        return number();
    }
    void literal(const char* word) {
        size_t len = std::strlen(word);
        if (text_.compare(pos_, len, word) != 0) throw std::runtime_error("invalid JSON literal");
        pos_ += len;
    }
    unsigned hex4() {
        unsigned result = 0;
        for (int i = 0; i < 4; ++i) {
            char c = take();
            result <<= 4;
            if (c >= '0' && c <= '9') result += c - '0';
            else if (c >= 'a' && c <= 'f') result += c - 'a' + 10;
            else if (c >= 'A' && c <= 'F') result += c - 'A' + 10;
            else throw std::runtime_error("invalid json: bad unicode escape");
        }
        return result;
    }
    void unicode(std::string& out) {
        unsigned cp = hex4();
        if (cp >= 0xd800 && cp <= 0xdbff) {
            if (take() != '\\' || take() != 'u') throw std::runtime_error("invalid json: missing low surrogate");
            unsigned low = hex4();
            if (low < 0xdc00 || low > 0xdfff) throw std::runtime_error("invalid json: bad low surrogate");
            cp = 0x10000 + ((cp - 0xd800) << 10) + low - 0xdc00;
        } else if (cp >= 0xdc00 && cp <= 0xdfff) {
            throw std::runtime_error("invalid json: lone low surrogate");
        }
        if (cp < 128) { out += static_cast<char>(cp); return; }
        int trailing = cp < 0x800 ? 1 : (cp < 0x10000 ? 2 : 3);
        unsigned prefix = trailing == 1 ? 0xc0 : (trailing == 2 ? 0xe0 : 0xf0);
        out += static_cast<char>(prefix | (cp >> (6 * trailing)));
        while (trailing) out += static_cast<char>(0x80 | ((cp >> (6 * --trailing)) & 63));
    }
    std::string string() {
        expect('"');
        std::string out;
        while (true) {
            char c = take();
            if (c == '"') break;
            if (static_cast<unsigned char>(c) < 32) throw std::runtime_error("invalid json: unescaped control");
            if (c != '\\') { out += c; continue; }
            char esc = take();
            switch (esc) {
                case '"': out += '"'; break;
                case '\\': out += '\\'; break;
                case '/': out += '/'; break;
                case 'b': out += '\b'; break;
                case 'f': out += '\f'; break;
                case 'n': out += '\n'; break;
                case 'r': out += '\r'; break;
                case 't': out += '\t'; break;
                case 'u': unicode(out); break;
                default: throw std::runtime_error("invalid json: bad escape");
            }
        }
        return out;
    }
    WValue number() {
        size_t start = pos_;
        bool floating = false;
        if (peek() == '-') ++pos_;
        auto digits = [&]() {
            if (peek() < '0' || peek() > '9') throw std::runtime_error("invalid json: expected digit");
            do { ++pos_; } while (peek() >= '0' && peek() <= '9');
        };
        if (peek() == '0') ++pos_; else digits();
        if (peek() == '.') { ++pos_; floating = true; digits(); }
        if (peek() == 'e' || peek() == 'E') {
            ++pos_;
            if (peek() == '-' || peek() == '+') ++pos_;
            floating = true;
            digits();
        }
        std::string raw = text_.substr(start, pos_ - start);
        if (floating || raw == "-0") return WValue::floating(std::stod(raw));
        return WValue::integer(std::stoll(raw));
    }
    WValue array(unsigned depth) {
        expect('[');
        WValue out = WValue::array();
        out.cls = "JsonArray";
        skip();
        if (peek() == ']') { ++pos_; return out; }
        while (true) {
            out.arr->push_back(value(depth));
            skip();
            char c = take();
            if (c == ']') break;
            if (c != ',') throw std::runtime_error("expected `,` or `]` in JSON array");
        }
        return out;
    }
    WValue object(unsigned depth) {
        expect('{');
        WValue out = WValue::object("Json");
        skip();
        if (peek() == '}') { ++pos_; return out; }
        while (true) {
            skip();
            std::string key = string();
            expect(':');
            (*out.obj)[key] = value(depth);
            skip();
            char c = take();
            if (c == '}') break;
            if (c != ',') throw std::runtime_error("expected `,` or `}` in JSON object");
        }
        return out;
    }
};

inline WValue w_json_parse(const std::string& text) { return WJsonParser(text).parse(); }

inline WValue w_yaml_parse(const std::string& text) {
    WValue out = WValue::object("Json");
    std::istringstream lines(text);
    std::string line;
    while (std::getline(lines, line)) {
        auto first = line.find_first_not_of(" \t\r");
        if (first == std::string::npos) continue;
        line = line.substr(first);
        if (line.empty() || line[0] == '#') continue;
        auto colon = line.find(':');
        if (colon == std::string::npos) continue;
        std::string key = line.substr(0, colon);
        std::string value = line.substr(colon + 1);
        while (!key.empty() && (key.back() == ' ' || key.back() == '\t')) key.pop_back();
        auto start = value.find_first_not_of(" \t");
        value = start == std::string::npos ? "" : value.substr(start);
        while (!value.empty() && (value.back() == ' ' || value.back() == '\t' || value.back() == '\r')) value.pop_back();
        WValue parsed;
        if (value == "true") parsed = WValue::boolean(true);
        else if (value == "false") parsed = WValue::boolean(false);
        else if (value == "null" || value.empty()) parsed = WValue::nil();
        else {
            bool numeric = !value.empty();
            for (char c : value) {
                if (!std::isdigit(static_cast<unsigned char>(c)) && c != '-' && c != '+' && c != '.') {
                    numeric = false;
                    break;
                }
            }
            if (numeric) {
                parsed = value.find('.') == std::string::npos
                    ? WValue::integer(std::stoll(value))
                    : WValue::floating(std::stod(value));
            } else {
                if (value.size() >= 2 && (value.front() == '"' || value.front() == '\'')) {
                    value = value.substr(1, value.size() - 2);
                }
                parsed = WValue::str(value);
            }
        }
        (*out.obj)[key] = parsed;
    }
    return out;
}

inline std::string w_trim_copy(std::string text) {
    auto begin = text.find_first_not_of(" \t\r\n");
    if (begin == std::string::npos) return "";
    auto end = text.find_last_not_of(" \t\r\n");
    return text.substr(begin, end - begin + 1);
}

inline WValue w_args_array();

// Metadata selectors are compared bytewise, in the same order as the
// compiler's BTreeMap. No per-row allocations or global constructors.
using WMetaKey = std::array<std::string_view, 4>;
struct WMetaRow {
    WMetaKey key;
    std::string_view payload;
};
template<size_t N>
inline const WMetaRow* w_meta_find(const WMetaRow (&rows)[N], const WMetaKey& key) {
    const auto* end = rows + N;
    const auto* it = std::lower_bound(rows, end, key,
        [](const WMetaRow& row, const WMetaKey& target) { return row.key < target; });
    return it != end && it->key == key ? it : nullptr;
}
inline std::string_view w_meta_index(std::string_view key) {
    const size_t first = !key.empty() && key.front() == '+' ? 1 : 0;
    if (first == key.size() || key.find_first_not_of("0123456789", first) != std::string_view::npos)
        return key;
    const auto digit = key.find_first_not_of('0', first);
    return key.substr(digit == std::string_view::npos ? key.size() - 1 : digit);
}
inline WValue w_meta_names(const WMetaRow* hit) {
    auto result = WValue::array();
    if (!hit) return result;
    // Only identifiers are packed this way. Annotation text is a separate
    // length-aware scalar and may itself contain embedded NULs.
    auto names = hit->payload;
    while (!names.empty()) {
        const auto end = names.find('\0');
        result.arr->push_back(WValue::str(std::string(names.substr(0, end))));
        if (end == std::string_view::npos) break;
        names.remove_prefix(end + 1);
    }
    return result;
}
std::string w_meta_kind(const std::string& target);
WValue w_meta_fields(const std::string& target);
WValue w_meta_annotations(const std::string& target);
bool w_meta_has(const std::string& target, const std::string& annotation);
std::string w_meta_get(const std::string& target, const std::string& annotation, const std::string& key);
std::string w_meta_field_type(const std::string& target, const std::string& field);
WValue w_meta_field_annotations(const std::string& target, const std::string& field);
std::string w_meta_field_get(const std::string& target, const std::string& field, const std::string& annotation, const std::string& key);
/// Zero-initialised instance for `reflect.new`; emitted per program.
WValue w_meta_new(const std::string& target);

inline std::string w_log_normalize(const std::string& level) {
    std::string value = level;
    for (char& c : value) c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    if (value == "warning") value = "warn";
    if (value != "trace" && value != "debug" && value != "info" && value != "warn" &&
        value != "error" && value != "off") {
        throw std::runtime_error("unknown log level `" + level + "`");
    }
    return value;
}

inline std::string w_log_upper(const std::string& level) {
    std::string upper = level;
    for (char& c : upper) c = static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
    return upper;
}

inline int w_log_rank(const std::string& level) {
    if (level == "trace") return 0;
    if (level == "debug") return 1;
    if (level == "info") return 2;
    if (level == "warn" || level == "warning") return 3;
    if (level == "error") return 4;
    return 5;
}

enum WLogAppender { W_LOG_CONSOLE = 0, W_LOG_FILE = 1, W_LOG_BOTH = 2 };

struct WLoggerState {
    std::mutex mu;
    std::string path;
    std::string level = "info";
    long long max_bytes = 10LL * 1024 * 1024;
    int max_files = 7;
    long long max_lines = 0;
    bool json = false;
    int appender = W_LOG_BOTH;
    std::string logger = "app";
    /// Fixed clock in epoch milliseconds; `-1` reads the host clock.
    long long clock_ms = -1;
    long long lines = 0;
};

inline WLoggerState& w_logger() {
    static WLoggerState state;
    return state;
}

inline bool w_log_enabled(const std::string& level) {
    WLoggerState& state = w_logger();
    std::lock_guard<std::mutex> lock(state.mu);
    return state.level != "off" && w_log_rank(level) >= w_log_rank(state.level);
}

/// Proleptic Gregorian (UTC) civil date from days since 1970-01-01, matching
/// the interpreter's `civil_from_days`.
inline void w_log_civil(long long days, int& year, int& month, int& day) {
    long long y = 1970;
    while (true) {
        bool leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        long long yd = leap ? 366 : 365;
        if (days < yd) break;
        days -= yd;
        y += 1;
    }
    int md[12] = {31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31};
    int m = 0;
    while (true) {
        int dim = md[m];
        bool leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        if (m == 1 && leap) dim = 29;
        if (days < dim) break;
        days -= dim;
        m += 1;
    }
    year = static_cast<int>(y);
    month = m + 1;
    day = static_cast<int>(days) + 1;
}

/// Returns `(full ISO stamp, date YYYY-MM-DD)`.
inline std::pair<std::string, std::string> w_log_stamp(long long ms) {
    if (ms < 0) ms = 0;
    long long seconds = ms / 1000;
    long long millis = ms % 1000;
    long long days = seconds / 86400;
    long long day_seconds = seconds % 86400;
    int year, month, day;
    w_log_civil(days, year, month, day);
    int hour = static_cast<int>(day_seconds / 3600);
    int minute = static_cast<int>((day_seconds % 3600) / 60);
    int second = static_cast<int>(day_seconds % 60);
    char full[40];
    std::snprintf(full, sizeof(full), "%04d-%02d-%02dT%02d:%02d:%02d.%03lldZ",
                  year, month, day, hour, minute, second, millis);
    char date[16];
    std::snprintf(date, sizeof(date), "%04d-%02d-%02d", year, month, day);
    return {std::string(full), std::string(date)};
}

/// Substitute `{}` placeholders with the display form of each argument. The
/// placeholder count must equal the argument count; a mismatch raises.
inline std::string w_log_format(const std::string& tpl,
                                const std::vector<WValue>& vals) {
    std::size_t placeholders = 0;
    for (std::size_t i = 0; i + 1 < tpl.size(); ++i) {
        if (tpl[i] == '{' && tpl[i + 1] == '}') placeholders += 1;
    }
    if (placeholders != vals.size()) {
        throw std::runtime_error("log message has " + std::to_string(placeholders) +
                                 " placeholder(s) `{}` but " +
                                 std::to_string(vals.size()) + " argument(s)");
    }
    std::string out;
    std::size_t idx = 0;
    std::size_t i = 0;
    while (i < tpl.size()) {
        if (i + 1 < tpl.size() && tpl[i] == '{' && tpl[i + 1] == '}') {
            out += w_display(vals[idx++]);
            i += 2;
        } else {
            out += tpl[i++];
        }
    }
    return out;
}

inline std::string w_log_json_str(const std::string& text) {
    return "\"" + w_json_escape(text) + "\"";
}

/// Rotated file name: `<stem>-<date>.<N><ext>`.
inline std::string w_log_numbered(const std::string& path, int index,
                                  const std::string& date) {
    std::filesystem::path p(path);
    std::string stem = p.stem().string();
    std::string ext = p.extension().string();
    std::string name = stem + "-" + date + "." + std::to_string(index) + ext;
    auto parent = p.parent_path();
    if (parent.empty()) return name;
    return (parent / name).string();
}

inline void w_log_rotate(const std::string& path, int max_files,
                         const std::string& date) {
    int retain = max_files < 1 ? 1 : max_files;
    std::error_code ec;
    std::string oldest = w_log_numbered(path, retain, date);
    if (std::filesystem::exists(oldest, ec)) std::filesystem::remove(oldest, ec);
    for (int index = retain - 1; index >= 1; --index) {
        std::string from = w_log_numbered(path, index, date);
        std::string to = w_log_numbered(path, index + 1, date);
        if (std::filesystem::exists(from, ec)) std::filesystem::rename(from, to, ec);
    }
    std::string first = w_log_numbered(path, 1, date);
    if (std::filesystem::exists(path, ec)) std::filesystem::rename(path, first, ec);
}

inline void w_log_write(const std::string& level, const std::string& message,
                        const WValue* fields) {
    WLoggerState& state = w_logger();
    long long clock_ms;
    {
        std::lock_guard<std::mutex> lock(state.mu);
        if (state.level == "off" || w_log_rank(level) < w_log_rank(state.level)) return;
        clock_ms = state.clock_ms;
    }
    long long ms = clock_ms >= 0 ? clock_ms
        : static_cast<long long>(
            std::chrono::duration_cast<std::chrono::milliseconds>(
                std::chrono::system_clock::now().time_since_epoch()).count());
    auto parts = w_log_stamp(ms);
    std::string stamp = parts.first;
    std::string date = parts.second;

    std::string upper = level;
    for (char& c : upper) c = static_cast<char>(std::toupper(static_cast<unsigned char>(c)));

    std::string line;
    {
        std::lock_guard<std::mutex> lock(state.mu);
        if (state.json) {
            std::string fields_json = "null";
            if (fields) fields_json = w_json_write(*fields, 0, 0);
            std::string body;
            auto field = [&](const std::string& key, const std::string& value) {
                if (!body.empty()) body += ",";
                body += w_log_json_str(key) + ":" + value;
            };
            field("timestamp", w_log_json_str(stamp));
            field("level", w_log_json_str(upper));
            field("logger", w_log_json_str(state.logger));
            field("message", w_log_json_str(message));
            field("fields", fields_json);
            field("stack", "null");
            field("code", "null");
            field("span", "null");
            line = "{" + body + "}\n";
        } else {
            std::string lv = upper;
            while (lv.size() < 5) lv += ' ';
            line = stamp + " " + lv + " [" + state.logger + "] " + message;
            if (fields && fields->kind == WValue::Kind::Object) {
                for (const auto& [key, value] : *fields->obj)
                    line += " " + key + "=" + w_json_write(value, 0, 0);
            } else if (fields) {
                line += " fields=" + w_json_write(*fields, 0, 0);
            }
            line += "\n";
        }

        bool to_console = state.appender == W_LOG_CONSOLE || state.appender == W_LOG_BOTH;
        bool to_file = state.appender == W_LOG_FILE || state.appender == W_LOG_BOTH;

        if (to_console) {
            if (w_log_rank(level) >= 3) w_eprint_text(line);
            else w_print_text(line);
        }
        if (to_file && !state.path.empty()) {
            std::filesystem::path p(state.path);
            std::error_code ec;
            if (auto parent = p.parent_path(); !parent.empty()) {
                std::filesystem::create_directories(parent, ec);
            }
            auto size = std::filesystem::exists(p, ec)
                            ? std::filesystem::file_size(p, ec)
                            : static_cast<std::uintmax_t>(0);
            bool size_roll = size > 0 &&
                             static_cast<long long>(size + line.size()) > state.max_bytes;
            bool count_roll = state.max_lines > 0 && state.lines >= state.max_lines;
            if (size_roll || count_roll) {
                w_log_rotate(state.path, state.max_files, date);
                state.lines = 0;
            }
            std::ofstream file(state.path, std::ios::app | std::ios::binary);
            if (file) file << line;
            state.lines += 1;
        }
    }
}

// --- Platform standard library: UUID / crypto -----------------------------
// These are byte-oriented implementations kept in the generated runtime so an
// AOT binary has no external crypto library dependency.

inline std::string w_hex_lower(const std::string& bytes) {
    static const char* digits = "0123456789abcdef";
    std::string out;
    out.reserve(bytes.size() * 2);
    for (unsigned char c : bytes) {
        out.push_back(digits[c >> 4]);
        out.push_back(digits[c & 0x0f]);
    }
    return out;
}

inline uint32_t w_rotr32(uint32_t x, uint32_t n) { return (x >> n) | (x << (32 - n)); }
inline uint64_t w_rotr64(uint64_t x, uint64_t n) { return (x >> n) | (x << (64 - n)); }

inline std::string w_sha256_raw(const std::string& input) {    static const uint32_t k[64] = {
        0x428a2f98u,0x71374491u,0xb5c0fbcfu,0xe9b5dba5u,0x3956c25bu,0x59f111f1u,0x923f82a4u,0xab1c5ed5u,
        0xd807aa98u,0x12835b01u,0x243185beu,0x550c7dc3u,0x72be5d74u,0x80deb1feu,0x9bdc06a7u,0xc19bf174u,
        0xe49b69c1u,0xefbe4786u,0x0fc19dc6u,0x240ca1ccu,0x2de92c6fu,0x4a7484aau,0x5cb0a9dcu,0x76f988dau,
        0x983e5152u,0xa831c66du,0xb00327c8u,0xbf597fc7u,0xc6e00bf3u,0xd5a79147u,0x06ca6351u,0x14292967u,
        0x27b70a85u,0x2e1b2138u,0x4d2c6dfcu,0x53380d13u,0x650a7354u,0x766a0abbu,0x81c2c92eu,0x92722c85u,
        0xa2bfe8a1u,0xa81a664bu,0xc24b8b70u,0xc76c51a3u,0xd192e819u,0xd6990624u,0xf40e3585u,0x106aa070u,
        0x19a4c116u,0x1e376c08u,0x2748774cu,0x34b0bcb5u,0x391c0cb3u,0x4ed8aa4au,0x5b9cca4fu,0x682e6ff3u,
        0x748f82eeu,0x78a5636fu,0x84c87814u,0x8cc70208u,0x90befffau,0xa4506cebu,0xbef9a3f7u,0xc67178f2u};
    uint32_t h[8] = {0x6a09e667u,0xbb67ae85u,0x3c6ef372u,0xa54ff53au,0x510e527fu,0x9b05688cu,0x1f83d9abu,0x5be0cd19u};
    uint64_t bits = static_cast<uint64_t>(input.size()) * 8u;
    std::string msg = input;
    msg.push_back(static_cast<char>(0x80));
    while (msg.size() % 64 != 56) msg.push_back('\0');
    for (int i = 7; i >= 0; --i) msg.push_back(static_cast<char>((bits >> (i * 8)) & 0xff));
    for (size_t off = 0; off < msg.size(); off += 64) {
        uint32_t w[64];
        for (int i = 0; i < 16; ++i) {
            w[i] = (static_cast<uint32_t>(static_cast<unsigned char>(msg[off + i * 4])) << 24) |
                   (static_cast<uint32_t>(static_cast<unsigned char>(msg[off + i * 4 + 1])) << 16) |
                   (static_cast<uint32_t>(static_cast<unsigned char>(msg[off + i * 4 + 2])) << 8) |
                   static_cast<uint32_t>(static_cast<unsigned char>(msg[off + i * 4 + 3]));
        }
        for (int i = 16; i < 64; ++i) {
            uint32_t s0 = w_rotr32(w[i - 15], 7) ^ w_rotr32(w[i - 15], 18) ^ (w[i - 15] >> 3);
            uint32_t s1 = w_rotr32(w[i - 2], 17) ^ w_rotr32(w[i - 2], 19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16] + s0 + w[i - 7] + s1;
        }
        uint32_t a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7];
        for (int i = 0; i < 64; ++i) {
            uint32_t s1 = w_rotr32(e, 6) ^ w_rotr32(e, 11) ^ w_rotr32(e, 25);
            uint32_t ch = (e & f) ^ ((~e) & g);
            uint32_t t1 = hh + s1 + ch + k[i] + w[i];
            uint32_t s0 = w_rotr32(a, 2) ^ w_rotr32(a, 13) ^ w_rotr32(a, 22);
            uint32_t maj = (a & b) ^ (a & c) ^ (b & c);
            uint32_t t2 = s0 + maj;
            hh = g; g = f; f = e; e = d + t1; d = c; c = b; b = a; a = t1 + t2;
        }
        h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e; h[5] += f; h[6] += g; h[7] += hh;
    }
    std::string out;
    out.reserve(32);
    for (uint32_t v : h) {
        out.push_back(static_cast<char>((v >> 24) & 0xff));
        out.push_back(static_cast<char>((v >> 16) & 0xff));
        out.push_back(static_cast<char>((v >> 8) & 0xff));
        out.push_back(static_cast<char>(v & 0xff));
    }
    return out;
}

inline std::string w_sha512_raw(const std::string& input) {
    static const uint64_t k[80] = {
        0x428a2f98d728ae22ULL,0x7137449123ef65cdULL,0xb5c0fbcfec4d3b2fULL,0xe9b5dba58189dbbcULL,
        0x3956c25bf348b538ULL,0x59f111f1b605d019ULL,0x923f82a4af194f9bULL,0xab1c5ed5da6d8118ULL,
        0xd807aa98a3030242ULL,0x12835b0145706fbeULL,0x243185be4ee4b28cULL,0x550c7dc3d5ffb4e2ULL,
        0x72be5d74f27b896fULL,0x80deb1fe3b1696b1ULL,0x9bdc06a725c71235ULL,0xc19bf174cf692694ULL,
        0xe49b69c19ef14ad2ULL,0xefbe4786384f25e3ULL,0x0fc19dc68b8cd5b5ULL,0x240ca1cc77ac9c65ULL,
        0x2de92c6f592b0275ULL,0x4a7484aa6ea6e483ULL,0x5cb0a9dcbd41fbd4ULL,0x76f988da831153b5ULL,
        0x983e5152ee66dfabULL,0xa831c66d2db43210ULL,0xb00327c898fb213fULL,0xbf597fc7beef0ee4ULL,
        0xc6e00bf33da88fc2ULL,0xd5a79147930aa725ULL,0x06ca6351e003826fULL,0x142929670a0e6e70ULL,
        0x27b70a8546d22ffcULL,0x2e1b21385c26c926ULL,0x4d2c6dfc5ac42aedULL,0x53380d139d95b3dfULL,
        0x650a73548baf63deULL,0x766a0abb3c77b2a8ULL,0x81c2c92e47edaee6ULL,0x92722c851482353bULL,
        0xa2bfe8a14cf10364ULL,0xa81a664bbc423001ULL,0xc24b8b70d0f89791ULL,0xc76c51a30654be30ULL,
        0xd192e819d6ef5218ULL,0xd69906245565a910ULL,0xf40e35855771202aULL,0x106aa07032bbd1b8ULL,
        0x19a4c116b8d2d0c8ULL,0x1e376c085141ab53ULL,0x2748774cdf8eeb99ULL,0x34b0bcb5e19b48a8ULL,
        0x391c0cb3c5c95a63ULL,0x4ed8aa4ae3418acbULL,0x5b9cca4f7763e373ULL,0x682e6ff3d6b2b8a3ULL,
        0x748f82ee5defb2fcULL,0x78a5636f43172f60ULL,0x84c87814a1f0ab72ULL,0x8cc702081a6439ecULL,
        0x90befffa23631e28ULL,0xa4506cebde82bde9ULL,0xbef9a3f7b2c67915ULL,0xc67178f2e372532bULL,
        0xca273eceea26619cULL,0xd186b8c721c0c207ULL,0xeada7dd6cde0eb1eULL,0xf57d4f7fee6ed178ULL,
        0x06f067aa72176fbaULL,0x0a637dc5a2c898a6ULL,0x113f9804bef90daeULL,0x1b710b35131c471bULL,
        0x28db77f523047d84ULL,0x32caab7b40c72493ULL,0x3c9ebe0a15c9bebcULL,0x431d67c49c100d4cULL,
        0x4cc5d4becb3e42b6ULL,0x597f299cfc657e2aULL,0x5fcb6fab3ad6faecULL,0x6c44198c4a475817ULL};
    uint64_t h[8] = {0x6a09e667f3bcc908ULL,0xbb67ae8584caa73bULL,0x3c6ef372fe94f82bULL,0xa54ff53a5f1d36f1ULL,
                     0x510e527fade682d1ULL,0x9b05688c2b3e6c1fULL,0x1f83d9abfb41bd6bULL,0x5be0cd19137e2179ULL};
    uint64_t bits = static_cast<uint64_t>(input.size()) * 8u;
    std::string msg = input;
    msg.push_back(static_cast<char>(0x80));
    while (msg.size() % 128 != 112) msg.push_back('\0');
    for (int i = 15; i >= 8; --i) msg.push_back('\0');
    for (int i = 7; i >= 0; --i) msg.push_back(static_cast<char>((bits >> (i * 8)) & 0xff));
    for (size_t off = 0; off < msg.size(); off += 128) {
        uint64_t w[80];
        for (int i = 0; i < 16; ++i) {
            uint64_t v = 0;
            for (int j = 0; j < 8; ++j) {
                v = (v << 8) | static_cast<unsigned char>(msg[off + i * 8 + j]);
            }
            w[i] = v;
        }
        for (int i = 16; i < 80; ++i) {
            uint64_t s0 = w_rotr64(w[i - 15], 1) ^ w_rotr64(w[i - 15], 8) ^ (w[i - 15] >> 7);
            uint64_t s1 = w_rotr64(w[i - 2], 19) ^ w_rotr64(w[i - 2], 61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16] + s0 + w[i - 7] + s1;
        }
        uint64_t a = h[0], b = h[1], c = h[2], d = h[3], e = h[4], f = h[5], g = h[6], hh = h[7];
        for (int i = 0; i < 80; ++i) {
            uint64_t s1 = w_rotr64(e, 14) ^ w_rotr64(e, 18) ^ w_rotr64(e, 41);
            uint64_t ch = (e & f) ^ ((~e) & g);
            uint64_t t1 = hh + s1 + ch + k[i] + w[i];
            uint64_t s0 = w_rotr64(a, 28) ^ w_rotr64(a, 34) ^ w_rotr64(a, 39);
            uint64_t maj = (a & b) ^ (a & c) ^ (b & c);
            uint64_t t2 = s0 + maj;
            hh = g; g = f; f = e; e = d + t1; d = c; c = b; b = a; a = t1 + t2;
        }
        h[0] += a; h[1] += b; h[2] += c; h[3] += d; h[4] += e; h[5] += f; h[6] += g; h[7] += hh;
    }
    std::string out;
    out.reserve(64);
    for (uint64_t v : h) {
        for (int i = 7; i >= 0; --i) out.push_back(static_cast<char>((v >> (i * 8)) & 0xff));
    }
    return out;
}

inline std::string w_sha256_hex(const std::string& input) { return w_hex_lower(w_sha256_raw(input)); }
inline std::string w_sha512_hex(const std::string& input) { return w_hex_lower(w_sha512_raw(input)); }

// SHA-1 is required by MySQL's mysql_native_password handshake. Do not use it
// for new password storage.
inline std::string w_sha1_raw(const std::string& data) {
    uint32_t h0 = 0x67452301u, h1 = 0xEFCDAB89u, h2 = 0x98BADCFEu, h3 = 0x10325476u, h4 = 0xC3D2E1F0u;
    std::string msg = data;
    const uint64_t bit_len = static_cast<uint64_t>(data.size()) * 8u;
    msg.push_back(static_cast<char>(0x80));
    while (msg.size() % 64 != 56) msg.push_back('\0');
    for (int i = 7; i >= 0; --i) msg.push_back(static_cast<char>((bit_len >> (i * 8)) & 0xff));
    for (size_t off = 0; off < msg.size(); off += 64) {
        uint32_t w[80];
        for (int i = 0; i < 16; ++i) {
            w[i] = (static_cast<uint32_t>(static_cast<unsigned char>(msg[off + i * 4])) << 24) |
                   (static_cast<uint32_t>(static_cast<unsigned char>(msg[off + i * 4 + 1])) << 16) |
                   (static_cast<uint32_t>(static_cast<unsigned char>(msg[off + i * 4 + 2])) << 8) |
                   static_cast<uint32_t>(static_cast<unsigned char>(msg[off + i * 4 + 3]));
        }
        for (int i = 16; i < 80; ++i) {
            uint32_t v = w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16];
            w[i] = (v << 1) | (v >> 31);
        }
        uint32_t a = h0, b = h1, c = h2, d = h3, e = h4;
        for (int i = 0; i < 80; ++i) {
            uint32_t f, k;
            if (i < 20) { f = (b & c) | (~b & d); k = 0x5A827999u; }
            else if (i < 40) { f = b ^ c ^ d; k = 0x6ED9EBA1u; }
            else if (i < 60) { f = (b & c) | (b & d) | (c & d); k = 0x8F1BBCDCu; }
            else { f = b ^ c ^ d; k = 0xCA62C1D6u; }
            uint32_t tmp = ((a << 5) | (a >> 27)) + f + e + k + w[i];
            e = d; d = c; c = (b << 30) | (b >> 2); b = a; a = tmp;
        }
        h0 += a; h1 += b; h2 += c; h3 += d; h4 += e;
    }
    std::string out;
    const uint32_t h[5] = {h0, h1, h2, h3, h4};
    for (uint32_t v : h) {
        for (int i = 3; i >= 0; --i) out.push_back(static_cast<char>((v >> (i * 8)) & 0xff));
    }
    return out;
}
inline std::string w_sha1_hex(const std::string& input) { return w_hex_lower(w_sha1_raw(input)); }

inline std::string w_hmac_sha256_raw(const std::string& key, const std::string& message) {
    const size_t block = 64;
    std::string k = key.size() > block ? w_sha256_raw(key) : key;
    k.resize(block, '\0');
    std::string inner(block, '\0'), outer(block, '\0');
    for (size_t i = 0; i < block; ++i) {
        inner[i] = static_cast<char>(static_cast<unsigned char>(k[i]) ^ 0x36);
        outer[i] = static_cast<char>(static_cast<unsigned char>(k[i]) ^ 0x5c);
    }
    return w_sha256_raw(outer + w_sha256_raw(inner + message));
}

inline std::string w_hmac_sha256_hex(const std::string& key, const std::string& message) {
    return w_hex_lower(w_hmac_sha256_raw(key, message));
}

inline std::string w_pbkdf2_sha256_raw(const std::string& password, const std::string& salt, int iterations) {
    if (iterations <= 0) throw std::runtime_error("crypto.pbkdf2_sha256: iterations must be greater than zero");
    std::string block_salt = salt;
    block_salt.push_back('\0');
    block_salt.push_back('\0');
    block_salt.push_back('\0');
    block_salt.push_back('\1');
    std::string u = w_hmac_sha256_raw(password, block_salt);
    std::string out = u;
    for (int i = 1; i < iterations; ++i) {
        u = w_hmac_sha256_raw(password, u);
        for (size_t j = 0; j < out.size() && j < u.size(); ++j) {
            out[j] = static_cast<char>(static_cast<unsigned char>(out[j]) ^ static_cast<unsigned char>(u[j]));
        }
    }
    return out;
}

inline std::string w_pbkdf2_sha256_hex(const std::string& password, const std::string& salt, int iterations) {
    return w_hex_lower(w_pbkdf2_sha256_raw(password, salt, iterations));
}

inline std::string w_base64_encode(const std::string& input) {
    static const char* table = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    std::string out;
    size_t i = 0;
    while (i + 2 < input.size()) {
        uint32_t v = (static_cast<unsigned char>(input[i]) << 16) |
                     (static_cast<unsigned char>(input[i + 1]) << 8) |
                     static_cast<unsigned char>(input[i + 2]);
        out.push_back(table[(v >> 18) & 63]);
        out.push_back(table[(v >> 12) & 63]);
        out.push_back(table[(v >> 6) & 63]);
        out.push_back(table[v & 63]);
        i += 3;
    }
    if (i < input.size()) {
        uint32_t v = static_cast<unsigned char>(input[i]) << 16;
        bool two = i + 1 < input.size();
        if (two) v |= static_cast<unsigned char>(input[i + 1]) << 8;
        out.push_back(table[(v >> 18) & 63]);
        out.push_back(table[(v >> 12) & 63]);
        out.push_back(two ? table[(v >> 6) & 63] : '=');
        out.push_back('=');
    }
    return out;
}

inline std::string w_base64_decode(const std::string& input) {
    auto value = [](unsigned char c) -> int {
        if (c >= 'A' && c <= 'Z') return c - 'A';
        if (c >= 'a' && c <= 'z') return c - 'a' + 26;
        if (c >= '0' && c <= '9') return c - '0' + 52;
        if (c == '+') return 62;
        if (c == '/') return 63;
        return -1;
    };
    std::string out;
    int buf = 0, bits = 0;
    for (unsigned char c : input) {
        if (c == '=' || c == '\n' || c == '\r' || c == ' ' || c == '\t') continue;
        int v = value(c);
        if (v < 0) throw std::runtime_error("crypto.base64_decode: invalid base64 input");
        buf = (buf << 6) | v;
        bits += 6;
        if (bits >= 8) {
            bits -= 8;
            out.push_back(static_cast<char>((buf >> bits) & 0xff));
        }
    }
    return out;
}

inline std::string w_hex_decode(const std::string& input) {
    auto value = [](unsigned char c) -> int {
        if (c >= '0' && c <= '9') return c - '0';
        if (c >= 'a' && c <= 'f') return c - 'a' + 10;
        if (c >= 'A' && c <= 'F') return c - 'A' + 10;
        return -1;
    };
    if (input.size() % 2 != 0) throw std::runtime_error("crypto.hex_decode: odd-length input");
    std::string out;
    for (size_t i = 0; i < input.size(); i += 2) {
        int hi = value(static_cast<unsigned char>(input[i]));
        int lo = value(static_cast<unsigned char>(input[i + 1]));
        if (hi < 0 || lo < 0) throw std::runtime_error("crypto.hex_decode: invalid hex input");
        out.push_back(static_cast<char>((hi << 4) | lo));
    }
    return out;
}

inline uint32_t w_crc32(const std::string& data) {
    static uint32_t table[256];
    static bool ready = false;
    if (!ready) {
        for (uint32_t i = 0; i < 256; ++i) {
            uint32_t c = i;
            for (int k = 0; k < 8; ++k) c = (c & 1) ? 0xedb88320u ^ (c >> 1) : c >> 1;
            table[i] = c;
        }
        ready = true;
    }
    uint32_t crc = 0xffffffffu;
    for (unsigned char ch : data) crc = table[(crc ^ ch) & 0xff] ^ (crc >> 8);
    return crc ^ 0xffffffffu;
}

inline uint32_t w_adler32(const std::string& data) {
    uint32_t a = 1, b = 0;
    for (unsigned char ch : data) {
        a = (a + ch) % 65521;
        b = (b + a) % 65521;
    }
    return (b << 16) | a;
}

// Stored (uncompressed) DEFLATE blocks. The result is a valid RFC 1951
// stream; it trades compression ratio for a dependency-free AOT runtime.
inline std::string w_deflate_stored(const std::string& data) {
    std::string out;
    size_t offset = 0;
    do {
        size_t chunk = std::min<size_t>(65535, data.size() - offset);
        bool final = offset + chunk == data.size();
        out.push_back(final ? 0x01 : 0x00);
        out.push_back(static_cast<char>(chunk & 0xff));
        out.push_back(static_cast<char>((chunk >> 8) & 0xff));
        uint16_t nlen = static_cast<uint16_t>(~chunk);
        out.push_back(static_cast<char>(nlen & 0xff));
        out.push_back(static_cast<char>((nlen >> 8) & 0xff));
        out.append(data, offset, chunk);
        offset += chunk;
    } while (offset < data.size());
    return out;
}

inline std::string w_inflate_stored(const std::string& data, size_t offset) {
    std::string out;
    bool final = false;
    while (!final) {
        if (offset >= data.size()) throw std::runtime_error("compress: truncated deflate stream");
        unsigned char header = static_cast<unsigned char>(data[offset++]);
        final = (header & 1) != 0;
        unsigned type = (header >> 1) & 3;
        if (type != 0) throw std::runtime_error("compress: only stored deflate blocks are supported in AOT");
        if (offset + 4 > data.size()) throw std::runtime_error("compress: truncated stored block");
        unsigned len = static_cast<unsigned char>(data[offset]) |
                       (static_cast<unsigned char>(data[offset + 1]) << 8);
        unsigned nlen = static_cast<unsigned char>(data[offset + 2]) |
                        (static_cast<unsigned char>(data[offset + 3]) << 8);
        offset += 4;
        if ((len ^ 0xffffu) != nlen) throw std::runtime_error("compress: stored block length mismatch");
        if (offset + len > data.size()) throw std::runtime_error("compress: truncated stored block data");
        out.append(data, offset, len);
        offset += len;
    }
    return out;
}

inline std::string w_gzip_encode(const std::string& data) {
    std::string out;
    const unsigned char header[] = {0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03};
    out.append(reinterpret_cast<const char*>(header), sizeof(header));
    out += w_deflate_stored(data);
    uint32_t crc = w_crc32(data);
    uint32_t size = static_cast<uint32_t>(data.size());
    for (int i = 0; i < 4; ++i) out.push_back(static_cast<char>((crc >> (i * 8)) & 0xff));
    for (int i = 0; i < 4; ++i) out.push_back(static_cast<char>((size >> (i * 8)) & 0xff));
    return out;
}

inline std::string w_gzip_decode(const std::string& data) {
    if (data.size() < 18 || static_cast<unsigned char>(data[0]) != 0x1f ||
        static_cast<unsigned char>(data[1]) != 0x8b || static_cast<unsigned char>(data[2]) != 0x08) {
        throw std::runtime_error("compress: invalid gzip header");
    }
    size_t offset = 10;
    unsigned flags = static_cast<unsigned char>(data[3]);
    if (flags & 4) {
        if (offset + 2 > data.size()) throw std::runtime_error("compress: truncated gzip extra");
        unsigned len = static_cast<unsigned char>(data[offset]) |
                       (static_cast<unsigned char>(data[offset + 1]) << 8);
        offset += 2 + len;
    }
    if (flags & 8) {
        while (offset < data.size() && data[offset] != '\0') ++offset;
        ++offset;
    }
    if (flags & 16) {
        while (offset < data.size() && data[offset] != '\0') ++offset;
        ++offset;
    }
    if (flags & 2) offset += 2;
    return w_inflate_stored(data, offset);
}

inline std::string w_zlib_encode(const std::string& data) {
    std::string out;
    out.push_back(static_cast<char>(0x78));
    out.push_back(static_cast<char>(0x01));
    out += w_deflate_stored(data);
    uint32_t adler = w_adler32(data);
    for (int i = 3; i >= 0; --i) out.push_back(static_cast<char>((adler >> (i * 8)) & 0xff));
    return out;
}

inline std::string w_zlib_decode(const std::string& data) {
    if (data.size() < 6) throw std::runtime_error("compress: invalid zlib stream");
    unsigned cmf = static_cast<unsigned char>(data[0]);
    unsigned flg = static_cast<unsigned char>(data[1]);
    if ((cmf & 0x0f) != 8 || ((cmf << 8) + flg) % 31 != 0) {
        throw std::runtime_error("compress: invalid zlib header");
    }
    return w_inflate_stored(data, 2);
}

inline std::string w_http_request(const std::string& url, const std::string& method, const std::string& body) {
    const std::string prefix = "http://";
    if (url.rfind(prefix, 0) != 0) {
        throw std::runtime_error("AOT http currently supports http:// only; https:// needs the interpreter or a TLS host");
    }
    std::string rest = url.substr(prefix.size());
    size_t slash = rest.find('/');
    std::string authority = slash == std::string::npos ? rest : rest.substr(0, slash);
    std::string path = slash == std::string::npos ? "/" : rest.substr(slash);
    std::string host = authority;
    std::string port = "80";
    size_t colon = authority.rfind(':');
    if (colon != std::string::npos) {
        host = authority.substr(0, colon);
        port = authority.substr(colon + 1);
    }
    if (host.empty()) throw std::runtime_error("http: empty host");

#ifdef _WIN32
    static bool winsock_ready = [] {
        WSADATA data;
        return WSAStartup(MAKEWORD(2, 2), &data) == 0;
    }();
    if (!winsock_ready) throw std::runtime_error("http: WSAStartup failed");
#endif

    struct addrinfo hints {};
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;
    struct addrinfo* addresses = nullptr;
    if (getaddrinfo(host.c_str(), port.c_str(), &hints, &addresses) != 0 || addresses == nullptr) {
        throw std::runtime_error("http: cannot resolve host `" + host + "`");
    }
#ifdef _WIN32
    SOCKET sock = INVALID_SOCKET;
#else
    int sock = -1;
#endif
    for (auto* address = addresses; address != nullptr; address = address->ai_next) {
#ifdef _WIN32
        sock = socket(address->ai_family, address->ai_socktype, address->ai_protocol);
        if (sock == INVALID_SOCKET) continue;
        if (connect(sock, address->ai_addr, static_cast<int>(address->ai_addrlen)) == 0) break;
        closesocket(sock);
        sock = INVALID_SOCKET;
#else
        sock = socket(address->ai_family, address->ai_socktype, address->ai_protocol);
        if (sock < 0) continue;
        if (connect(sock, address->ai_addr, address->ai_addrlen) == 0) break;
        close(sock);
        sock = -1;
#endif
    }
    freeaddrinfo(addresses);
#ifdef _WIN32
    if (sock == INVALID_SOCKET) throw std::runtime_error("http: cannot connect to `" + authority + "`");
#else
    if (sock < 0) throw std::runtime_error("http: cannot connect to `" + authority + "`");
#endif

    std::string request = method + " " + path + " HTTP/1.1\r\nHost: " + authority +
                          "\r\nConnection: close\r\n";
    if (method == "POST") {
        request += "Content-Type: text/plain; charset=utf-8\r\nContent-Length: " +
                   std::to_string(body.size()) + "\r\n";
    }
    request += "\r\n" + body;
    size_t sent = 0;
    while (sent < request.size()) {
#ifdef _WIN32
        int n = send(sock, request.data() + sent, static_cast<int>(request.size() - sent), 0);
#else
        ssize_t n = send(sock, request.data() + sent, request.size() - sent, 0);
#endif
        if (n <= 0) {
#ifdef _WIN32
            closesocket(sock);
#else
            close(sock);
#endif
            throw std::runtime_error("http: send failed");
        }
        sent += static_cast<size_t>(n);
    }

    std::string response;
    char buffer[8192];
    while (true) {
#ifdef _WIN32
        int n = recv(sock, buffer, sizeof(buffer), 0);
#else
        ssize_t n = recv(sock, buffer, sizeof(buffer), 0);
#endif
        if (n <= 0) break;
        response.append(buffer, static_cast<size_t>(n));
    }
#ifdef _WIN32
    closesocket(sock);
#else
    close(sock);
#endif
    return response;
}

inline WValue w_http_json(const std::string& url, const std::string& method, const std::string& body) {
    std::string response = w_http_request(url, method, body);
    size_t line_end = response.find("\r\n");
    std::string status_line = line_end == std::string::npos ? response : response.substr(0, line_end);
    int status = 0;
    size_t space = status_line.find(' ');
    if (space != std::string::npos) status = std::atoi(status_line.c_str() + space + 1);
    size_t body_start = response.find("\r\n\r\n");
    std::string headers_text = line_end == std::string::npos ? "" :
        response.substr(line_end + 2, body_start == std::string::npos ? std::string::npos : body_start - line_end - 2);
    std::string body_text = body_start == std::string::npos ? "" : response.substr(body_start + 4);
    WValue result = WValue::object("Json");
    if (!result.obj) result.obj = std::make_shared<std::map<std::string, WValue>>();
    (*result.obj)["status"] = WValue::integer(status);
    WValue headers = WValue::object("Json");
    if (!headers.obj) headers.obj = std::make_shared<std::map<std::string, WValue>>();
    size_t at = 0;
    while (at < headers_text.size()) {
        size_t end = headers_text.find("\r\n", at);
        std::string line = headers_text.substr(at, end == std::string::npos ? std::string::npos : end - at);
        size_t colon = line.find(':');
        if (colon != std::string::npos) {
            std::string name = line.substr(0, colon);
            std::string value = line.substr(colon + 1);
            while (!value.empty() && (value.front() == ' ' || value.front() == '\t')) value.erase(value.begin());
            (*headers.obj)[name] = WValue::str(value);
        }
        if (end == std::string::npos) break;
        at = end + 2;
    }
    (*result.obj)["headers"] = headers;
    (*result.obj)["body"] = WValue::str(body_text);
    return result;
}

struct WNetHandle {
#ifdef _WIN32
    SOCKET fd = INVALID_SOCKET;
#else
    int fd = -1;
#endif
    bool udp = false;
    bool ws = false;
    bool ws_server = false;
    std::string ws_buffer;
    ~WNetHandle() {
#ifdef _WIN32
        if (fd == INVALID_SOCKET) return;
        closesocket(fd);
#else
        if (fd < 0) return;
        close(fd);
#endif
    }
};

inline std::mutex& w_net_mutex() {
    static std::mutex mutex;
    return mutex;
}

inline std::map<long long, std::shared_ptr<WNetHandle>>& w_net_handles() {
    static std::map<long long, std::shared_ptr<WNetHandle>> handles;
    return handles;
}

inline long long w_net_next_handle = 1;

inline std::string w_net_error() {
#ifdef _WIN32
    return "socket error " + std::to_string(WSAGetLastError());
#else
    return std::strerror(errno);
#endif
}

inline void w_net_ready() {
#ifdef _WIN32
    static bool ready = [] {
        WSADATA data;
        return WSAStartup(MAKEWORD(2, 2), &data) == 0;
    }();
    if (!ready) throw std::runtime_error("net: WSAStartup failed");
#endif
}

inline std::shared_ptr<WNetHandle> w_net_handle(long long id) {
    std::lock_guard<std::mutex> lock(w_net_mutex());
    auto it = w_net_handles().find(id);
    if (it == w_net_handles().end()) throw std::runtime_error("net: invalid handle " + std::to_string(id));
    return it->second;
}

inline long long w_net_store(std::shared_ptr<WNetHandle> handle) {
    std::lock_guard<std::mutex> lock(w_net_mutex());
    long long id = w_net_next_handle++;
    w_net_handles()[id] = std::move(handle);
    return id;
}

inline void w_net_split_address(const std::string& address, std::string& host, std::string& port) {
    size_t colon = address.rfind(':');
    if (colon == std::string::npos) throw std::runtime_error("net: address must be host:port");
    host = address.substr(0, colon);
    port = address.substr(colon + 1);
    if (host.size() >= 2 && host.front() == '[' && host.back() == ']') {
        host = host.substr(1, host.size() - 2);
    }
}

inline struct addrinfo* w_net_resolve(const std::string& address, int socktype, bool passive) {
    std::string host, port;
    w_net_split_address(address, host, port);
    addrinfo hints{};
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = socktype;
    hints.ai_flags = passive ? AI_PASSIVE : 0;
    addrinfo* result = nullptr;
    int rc = getaddrinfo(host.empty() ? nullptr : host.c_str(), port.c_str(), &hints, &result);
    if (rc != 0) throw std::runtime_error("net: cannot resolve " + address);
    return result;
}

inline std::string w_net_format_address(const sockaddr* address, socklen_t length) {
    char host[NI_MAXHOST] = {};
    char service[NI_MAXSERV] = {};
    if (getnameinfo(address, length, host, sizeof(host), service, sizeof(service),
                    NI_NUMERICHOST | NI_NUMERICSERV) != 0) {
        return "";
    }
    return std::string(host) + ":" + service;
}

inline long long w_net_tcp_listen(const std::string& address) {
    w_net_ready();
    addrinfo* candidates = w_net_resolve(address, SOCK_STREAM, true);
    std::shared_ptr<WNetHandle> handle;
    for (addrinfo* it = candidates; it != nullptr; it = it->ai_next) {
        auto candidate = std::make_shared<WNetHandle>();
#ifdef _WIN32
        candidate->fd = socket(it->ai_family, it->ai_socktype, it->ai_protocol);
        if (candidate->fd == INVALID_SOCKET) continue;
#else
        candidate->fd = socket(it->ai_family, it->ai_socktype, it->ai_protocol);
        if (candidate->fd < 0) continue;
#endif
        int reuse = 1;
        setsockopt(candidate->fd, SOL_SOCKET, SO_REUSEADDR,
                   reinterpret_cast<const char*>(&reuse), sizeof(reuse));
        if (bind(candidate->fd, it->ai_addr, static_cast<socklen_t>(it->ai_addrlen)) == 0 &&
            listen(candidate->fd, 16) == 0) {
            handle = candidate;
            break;
        }
#ifdef _WIN32
        closesocket(candidate->fd);
#else
        close(candidate->fd);
#endif
#ifdef _WIN32
        candidate->fd = INVALID_SOCKET;
#else
        candidate->fd = -1;
#endif
    }
    freeaddrinfo(candidates);
    if (!handle) throw std::runtime_error("net.tcp_listen: cannot bind " + address);
    return w_net_store(handle);
}

inline long long w_net_tcp_accept(long long listener) {
    auto server = w_net_handle(listener);
    auto client = std::make_shared<WNetHandle>();
#ifdef _WIN32
    client->fd = accept(server->fd, nullptr, nullptr);
    if (client->fd == INVALID_SOCKET) throw std::runtime_error("net.tcp_accept: " + w_net_error());
#else
    client->fd = accept(server->fd, nullptr, nullptr);
    if (client->fd < 0) throw std::runtime_error("net.tcp_accept: " + w_net_error());
#endif
    return w_net_store(client);
}

inline long long w_net_tcp_connect(const std::string& address) {
    w_net_ready();
    addrinfo* candidates = w_net_resolve(address, SOCK_STREAM, false);
    std::shared_ptr<WNetHandle> handle;
    for (addrinfo* it = candidates; it != nullptr; it = it->ai_next) {
        auto candidate = std::make_shared<WNetHandle>();
#ifdef _WIN32
        candidate->fd = socket(it->ai_family, it->ai_socktype, it->ai_protocol);
        if (candidate->fd == INVALID_SOCKET) continue;
#else
        candidate->fd = socket(it->ai_family, it->ai_socktype, it->ai_protocol);
        if (candidate->fd < 0) continue;
#endif
        if (connect(candidate->fd, it->ai_addr, static_cast<socklen_t>(it->ai_addrlen)) == 0) {
            handle = candidate;
            break;
        }
#ifdef _WIN32
        closesocket(candidate->fd);
#else
        close(candidate->fd);
#endif
#ifdef _WIN32
        candidate->fd = INVALID_SOCKET;
#else
        candidate->fd = -1;
#endif
    }
    freeaddrinfo(candidates);
    if (!handle) throw std::runtime_error("net.tcp_connect: cannot connect " + address);
    return w_net_store(handle);
}

inline long long w_net_tcp_send(long long id, std::string_view data) {
    auto handle = w_net_handle(id);
    size_t done = 0;
    while (done < data.size()) {
        const auto count = static_cast<int>(std::min<size_t>(data.size() - done, 0x7fffffff));
#ifdef MSG_NOSIGNAL
        const int flags = MSG_NOSIGNAL;
#else
        const int flags = 0;
#endif
        int sent = static_cast<int>(send(handle->fd, data.data() + done, count, flags));
        if (sent <= 0) throw std::runtime_error("net.tcp_send: " + w_net_error());
        done += static_cast<size_t>(sent);
    }
    return static_cast<long long>(done);
}

inline std::string w_net_tcp_recv(long long id, long long max_bytes) {
    auto handle = w_net_handle(id);
    if (max_bytes < 0) throw std::runtime_error("net.tcp_recv: max must be >= 0");
    std::string buffer(static_cast<size_t>(max_bytes), '\0');
    int received = static_cast<int>(recv(handle->fd, buffer.data(), static_cast<int>(buffer.size()), 0));
    if (received < 0) throw std::runtime_error("net.tcp_recv: " + w_net_error());
    buffer.resize(static_cast<size_t>(received));
    return buffer;
}

inline long long w_net_udp_bind(const std::string& address) {
    w_net_ready();
    addrinfo* candidates = w_net_resolve(address, SOCK_DGRAM, true);
    std::shared_ptr<WNetHandle> handle;
    for (addrinfo* it = candidates; it != nullptr; it = it->ai_next) {
        auto candidate = std::make_shared<WNetHandle>();
        candidate->udp = true;
#ifdef _WIN32
        candidate->fd = socket(it->ai_family, it->ai_socktype, it->ai_protocol);
        if (candidate->fd == INVALID_SOCKET) continue;
#else
        candidate->fd = socket(it->ai_family, it->ai_socktype, it->ai_protocol);
        if (candidate->fd < 0) continue;
#endif
        if (bind(candidate->fd, it->ai_addr, static_cast<socklen_t>(it->ai_addrlen)) == 0) {
            handle = candidate;
            break;
        }
#ifdef _WIN32
        closesocket(candidate->fd);
#else
        close(candidate->fd);
#endif
#ifdef _WIN32
        candidate->fd = INVALID_SOCKET;
#else
        candidate->fd = -1;
#endif
    }
    freeaddrinfo(candidates);
    if (!handle) throw std::runtime_error("net.udp_bind: cannot bind " + address);
    return w_net_store(handle);
}

inline long long w_net_udp_send(long long id, const std::string& address, const std::string& data) {
    auto handle = w_net_handle(id);
    addrinfo* candidates = w_net_resolve(address, SOCK_DGRAM, false);
    int sent = -1;
    for (addrinfo* it = candidates; it != nullptr; it = it->ai_next) {
        sent = static_cast<int>(sendto(handle->fd, data.data(), static_cast<int>(data.size()), 0,
                                      it->ai_addr, static_cast<socklen_t>(it->ai_addrlen)));
        if (sent >= 0) break;
    }
    freeaddrinfo(candidates);
    if (sent < 0) throw std::runtime_error("net.udp_send: " + w_net_error());
    return sent;
}

inline std::string w_net_udp_recv(long long id, long long max_bytes) {
    auto handle = w_net_handle(id);
    if (max_bytes < 0) throw std::runtime_error("net.udp_recv: max must be >= 0");
    std::string buffer(static_cast<size_t>(max_bytes), '\0');
    int received = static_cast<int>(recvfrom(handle->fd, buffer.data(), static_cast<int>(buffer.size()), 0,
                                             nullptr, nullptr));
    if (received < 0) throw std::runtime_error("net.udp_recv: " + w_net_error());
    buffer.resize(static_cast<size_t>(received));
    return buffer;
}

inline void w_net_set_timeout(long long id, long long milliseconds) {
    auto handle = w_net_handle(id);
#ifdef _WIN32
    DWORD timeout = static_cast<DWORD>(milliseconds);
    setsockopt(handle->fd, SOL_SOCKET, SO_RCVTIMEO,
               reinterpret_cast<const char*>(&timeout), sizeof(timeout));
#else
    timeval timeout{};
    timeout.tv_sec = static_cast<time_t>(milliseconds / 1000);
    timeout.tv_usec = static_cast<suseconds_t>((milliseconds % 1000) * 1000);
    setsockopt(handle->fd, SOL_SOCKET, SO_RCVTIMEO, &timeout, sizeof(timeout));
#endif
}

inline std::string w_net_local_addr(long long id) {
    auto handle = w_net_handle(id);
    sockaddr_storage address{};
    socklen_t length = sizeof(address);
    if (getsockname(handle->fd, reinterpret_cast<sockaddr*>(&address), &length) != 0) return "";
    return w_net_format_address(reinterpret_cast<sockaddr*>(&address), length);
}

inline std::string w_net_peer_addr(long long id) {
    auto handle = w_net_handle(id);
    sockaddr_storage address{};
    socklen_t length = sizeof(address);
    if (getpeername(handle->fd, reinterpret_cast<sockaddr*>(&address), &length) != 0) return "";
    return w_net_format_address(reinterpret_cast<sockaddr*>(&address), length);
}

inline void w_net_close(long long id) {
    std::lock_guard<std::mutex> lock(w_net_mutex());
    if (w_net_handles().erase(id) == 0) {
        throw std::runtime_error("net: invalid handle " + std::to_string(id));
    }
}

inline std::string w_ws_accept_key(const std::string& key) {
    static const std::string guid = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    return w_base64_encode(w_sha1_raw(key + guid));
}

inline std::string w_ws_random_key() {
    std::random_device device;
    std::string bytes(16, '\0');
    for (char& byte : bytes) byte = static_cast<char>(device() & 0xff);
    return w_base64_encode(bytes);
}

inline void w_ws_write_all(const std::shared_ptr<WNetHandle>& handle, const std::string& data) {
    size_t sent = 0;
    while (sent < data.size()) {
#ifdef _WIN32
        int n = send(handle->fd, data.data() + sent, static_cast<int>(data.size() - sent), 0);
#else
        ssize_t n = send(handle->fd, data.data() + sent, data.size() - sent, 0);
#endif
        if (n <= 0) throw std::runtime_error("ws: send failed");
        sent += static_cast<size_t>(n);
    }
}

inline std::string w_ws_read_until(const std::shared_ptr<WNetHandle>& handle, const std::string& marker) {
    char buffer[4096];
    while (handle->ws_buffer.find(marker) == std::string::npos) {
#ifdef _WIN32
        int n = recv(handle->fd, buffer, sizeof(buffer), 0);
#else
        ssize_t n = recv(handle->fd, buffer, sizeof(buffer), 0);
#endif
        if (n <= 0) throw std::runtime_error("ws: connection closed during handshake");
        handle->ws_buffer.append(buffer, static_cast<size_t>(n));
    }
    size_t end = handle->ws_buffer.find(marker) + marker.size();
    std::string result = handle->ws_buffer.substr(0, end);
    handle->ws_buffer.erase(0, end);
    return result;
}

inline std::string w_ws_read_exact(const std::shared_ptr<WNetHandle>& handle, size_t count) {
    while (handle->ws_buffer.size() < count) {
        char buffer[4096];
        size_t want = std::min(sizeof(buffer), count - handle->ws_buffer.size());
#ifdef _WIN32
        int n = recv(handle->fd, buffer, static_cast<int>(want), 0);
#else
        ssize_t n = recv(handle->fd, buffer, want, 0);
#endif
        if (n <= 0) throw std::runtime_error("ws: connection closed");
        handle->ws_buffer.append(buffer, static_cast<size_t>(n));
    }
    std::string result = handle->ws_buffer.substr(0, count);
    handle->ws_buffer.erase(0, count);
    return result;
}

inline long long w_ws_listen(const std::string& address) {
    long long id = w_net_tcp_listen(address);
    auto handle = w_net_handle(id);
    handle->ws = true;
    return id;
}

inline long long w_ws_accept(long long listener) {
    auto server = w_net_handle(listener);
    long long id = w_net_tcp_accept(listener);
    auto handle = w_net_handle(id);
    handle->ws = true;
    handle->ws_server = true;
    std::string request = w_ws_read_until(handle, "\r\n\r\n");
    std::string key;
    size_t at = 0;
    while (at < request.size()) {
        size_t end = request.find("\r\n", at);
        std::string line = request.substr(at, end == std::string::npos ? std::string::npos : end - at);
        std::string lower = line;
        std::transform(lower.begin(), lower.end(), lower.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        if (lower.rfind("sec-websocket-key:", 0) == 0) key = line.substr(18);
        if (end == std::string::npos) break;
        at = end + 2;
    }
    while (!key.empty() && (key.front() == ' ' || key.front() == '\t')) key.erase(key.begin());
    while (!key.empty() && (key.back() == '\r' || key.back() == ' ' || key.back() == '\t')) key.pop_back();
    if (key.empty()) throw std::runtime_error("ws.accept: missing Sec-WebSocket-Key");
    std::string response = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: " +
                           w_ws_accept_key(key) + "\r\n\r\n";
    w_ws_write_all(handle, response);
    (void)server;
    return id;
}

inline long long w_ws_connect(const std::string& url) {
    if (url.rfind("ws://", 0) != 0) {
        throw std::runtime_error("ws.connect: only ws:// is available in the AOT backend yet");
    }
    std::string rest = url.substr(5);
    size_t slash = rest.find('/');
    std::string authority = slash == std::string::npos ? rest : rest.substr(0, slash);
    std::string path = slash == std::string::npos ? "/" : rest.substr(slash);
    if (authority.find(':') == std::string::npos) authority += ":80";
    long long id = w_net_tcp_connect(authority);
    auto handle = w_net_handle(id);
    handle->ws = true;
    handle->ws_server = false;
    std::string key = w_ws_random_key();
    std::string host = authority.substr(0, authority.rfind(':'));
    std::string request = "GET " + path + " HTTP/1.1\r\nHost: " + host +
                          "\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: " + key +
                          "\r\nSec-WebSocket-Version: 13\r\n\r\n";
    w_ws_write_all(handle, request);
    std::string response = w_ws_read_until(handle, "\r\n\r\n");
    if (response.find(" 101 ") == std::string::npos) {
        throw std::runtime_error("ws.connect: server rejected upgrade");
    }
    return id;
}

inline void w_ws_send(long long id, const std::string& payload) {
    auto handle = w_net_handle(id);
    if (!handle->ws) throw std::runtime_error("ws.send: handle is not a websocket");
    std::string frame;
    frame.push_back(static_cast<char>(0x81));
    if (payload.size() <= 125) {
        frame.push_back(static_cast<char>(payload.size()));
    } else if (payload.size() <= 65535) {
        frame.push_back(static_cast<char>(126));
        frame.push_back(static_cast<char>((payload.size() >> 8) & 0xff));
        frame.push_back(static_cast<char>(payload.size() & 0xff));
    } else {
        frame.push_back(static_cast<char>(127));
        for (int i = 7; i >= 0; --i) frame.push_back(static_cast<char>((payload.size() >> (i * 8)) & 0xff));
    }
    if (!handle->ws_server) {
        frame[1] = static_cast<char>(frame[1] | 0x80);
        std::random_device device;
        char mask[4] = {
            static_cast<char>(device() & 0xff), static_cast<char>(device() & 0xff),
            static_cast<char>(device() & 0xff), static_cast<char>(device() & 0xff)
        };
        frame.append(mask, 4);
        for (size_t i = 0; i < payload.size(); ++i) {
            frame.push_back(static_cast<char>(payload[i] ^ mask[i % 4]));
        }
    } else {
        frame += payload;
    }
    w_ws_write_all(handle, frame);
}

inline std::string w_ws_recv(long long id) {
    auto handle = w_net_handle(id);
    if (!handle->ws) throw std::runtime_error("ws.recv: handle is not a websocket");
    while (true) {
        std::string header = w_ws_read_exact(handle, 2);
        unsigned char first = static_cast<unsigned char>(header[0]);
        unsigned char second = static_cast<unsigned char>(header[1]);
        bool masked = (second & 0x80) != 0;
        uint64_t length = second & 0x7f;
        if (length == 126) {
            std::string ext = w_ws_read_exact(handle, 2);
            length = (static_cast<uint64_t>(static_cast<unsigned char>(ext[0])) << 8) |
                     static_cast<unsigned char>(ext[1]);
        } else if (length == 127) {
            std::string ext = w_ws_read_exact(handle, 8);
            length = 0;
            for (unsigned char byte : ext) length = (length << 8) | byte;
        }
        std::string mask;
        if (masked) mask = w_ws_read_exact(handle, 4);
        std::string payload = w_ws_read_exact(handle, static_cast<size_t>(length));
        if (masked) {
            for (size_t i = 0; i < payload.size(); ++i) {
                payload[i] = static_cast<char>(payload[i] ^ mask[i % 4]);
            }
        }
        unsigned char opcode = first & 0x0f;
        if (opcode == 0x8) return "";
        if (opcode == 0x9) {
            std::string pong;
            pong.push_back(static_cast<char>(0x8a));
            pong.push_back(static_cast<char>(payload.size()));
            pong += payload;
            w_ws_write_all(handle, pong);
            continue;
        }
        if (opcode == 0x1 || opcode == 0x2 || opcode == 0x0) return payload;
    }
}

inline std::pair<std::string, std::string> w_http_request_line(const std::string& request) {
    size_t end = request.find("\r\n");
    std::string line = end == std::string::npos ? request : request.substr(0, end);
    size_t first = line.find(' ');
    if (first == std::string::npos) return {line, ""};
    size_t second = line.find(' ', first + 1);
    std::string target = second == std::string::npos ? line.substr(first + 1)
                                                     : line.substr(first + 1, second - first - 1);
    return {line.substr(0, first), target};
}

inline std::string w_http_request_method(const std::string& request) {
    return w_http_request_line(request).first;
}

inline std::string w_http_request_path(const std::string& request) {
    std::string target = w_http_request_line(request).second;
    size_t cut = target.find_first_of("?#");
    return cut == std::string::npos ? target : target.substr(0, cut);
}

inline std::string w_http_request_query(const std::string& request) {
    std::string target = w_http_request_line(request).second;
    size_t start = target.find('?');
    if (start == std::string::npos) return "";
    std::string query = target.substr(start + 1);
    size_t hash = query.find('#');
    return hash == std::string::npos ? query : query.substr(0, hash);
}

inline std::string w_http_lower(std::string text) {
    for (char& c : text) c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    return text;
}

inline std::string w_http_request_header(const std::string& request, const std::string& name) {
    std::string wanted = w_http_lower(name);
    size_t pos = request.find("\r\n");
    while (pos != std::string::npos) {
        size_t start = pos + 2;
        size_t end = request.find("\r\n", start);
        if (end == std::string::npos) break;
        std::string line = request.substr(start, end - start);
        if (line.empty()) break;
        size_t colon = line.find(':');
        if (colon != std::string::npos && w_http_lower(line.substr(0, colon)) == wanted) {
            size_t value_start = colon + 1;
            while (value_start < line.size() && std::isspace(static_cast<unsigned char>(line[value_start]))) ++value_start;
            return line.substr(value_start);
        }
        pos = end;
    }
    return "";
}

inline std::string w_http_response_text(int status, const std::string& content_type, const std::string& body) {
    const char* reason = "OK";
    switch (status) {
        case 201: reason = "Created"; break;
        case 204: reason = "No Content"; break;
        case 301: reason = "Moved Permanently"; break;
        case 302: reason = "Found"; break;
        case 304: reason = "Not Modified"; break;
        case 400: reason = "Bad Request"; break;
        case 401: reason = "Unauthorized"; break;
        case 403: reason = "Forbidden"; break;
        case 404: reason = "Not Found"; break;
        case 405: reason = "Method Not Allowed"; break;
        case 409: reason = "Conflict"; break;
        case 429: reason = "Too Many Requests"; break;
        case 500: reason = "Internal Server Error"; break;
        case 502: reason = "Bad Gateway"; break;
        case 503: reason = "Service Unavailable"; break;
        default: break;
    }
    return "HTTP/1.1 " + std::to_string(status) + " " + reason + "\r\nContent-Type: " + content_type +
           "\r\nContent-Length: " + std::to_string(body.size()) + "\r\nConnection: close\r\n\r\n" + body;
}

inline WValue w_http_serve(int port, const std::function<std::string(const std::string&)>& handler) {
#ifdef _WIN32
    static bool winsock_ready = [] {
        WSADATA data;
        return WSAStartup(MAKEWORD(2, 2), &data) == 0;
    }();
    if (!winsock_ready) throw std::runtime_error("http.serve: WSAStartup failed");
#endif
#ifdef _WIN32
    SOCKET server = socket(AF_INET, SOCK_STREAM, 0);
    if (server == INVALID_SOCKET) throw std::runtime_error("http.serve: cannot create socket");
#else
    int server = socket(AF_INET, SOCK_STREAM, 0);
    if (server < 0) throw std::runtime_error("http.serve: cannot create socket");
#endif
    int reuse = 1;
    setsockopt(server, SOL_SOCKET, SO_REUSEADDR,
               reinterpret_cast<const char*>(&reuse), sizeof(reuse));
    sockaddr_in address{};
    address.sin_family = AF_INET;
    address.sin_addr.s_addr = htonl(INADDR_ANY);
    address.sin_port = htons(static_cast<unsigned short>(port));
    if (bind(server, reinterpret_cast<sockaddr*>(&address), sizeof(address)) != 0) {
#ifdef _WIN32
        closesocket(server);
#else
        close(server);
#endif
        throw std::runtime_error("http.serve: cannot bind port " + std::to_string(port));
    }
    if (listen(server, 16) != 0) {
#ifdef _WIN32
        closesocket(server);
#else
        close(server);
#endif
        throw std::runtime_error("http.serve: cannot listen");
    }
    while (true) {
#ifdef _WIN32
        SOCKET client = accept(server, nullptr, nullptr);
        if (client == INVALID_SOCKET) continue;
#else
        int client = accept(server, nullptr, nullptr);
        if (client < 0) continue;
#endif
        std::string request;
        char buffer[8192];
        while (true) {
#ifdef _WIN32
            int n = recv(client, buffer, sizeof(buffer), 0);
#else
            ssize_t n = recv(client, buffer, sizeof(buffer), 0);
#endif
            if (n <= 0) break;
            request.append(buffer, static_cast<size_t>(n));
            if (request.find("\r\n\r\n") != std::string::npos) break;
        }
        std::string response;
        try {
            response = handler(request);
        } catch (const std::exception& error) {
            response = std::string("HTTP/1.1 500 Internal Server Error\r\nContent-Length: ") +
                       std::to_string(std::strlen(error.what())) + "\r\nConnection: close\r\n\r\n" + error.what();
        }
        if (response.rfind("HTTP/", 0) != 0) {
            response = "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: " +
                       std::to_string(response.size()) + "\r\nConnection: close\r\n\r\n" + response;
        }
        size_t sent = 0;
        while (sent < response.size()) {
#ifdef _WIN32
            int n = send(client, response.data() + sent, static_cast<int>(response.size() - sent), 0);
            if (n <= 0) break;
#else
            ssize_t n = send(client, response.data() + sent, response.size() - sent, 0);
            if (n <= 0) break;
#endif
            sent += static_cast<size_t>(n);
        }
#ifdef _WIN32
        closesocket(client);
#else
        close(client);
#endif
    }
    return WValue::nil();
}

inline std::string w_uuid_string(bool v7) {
    static thread_local std::mt19937_64 rng([] {
        std::random_device rd;
        return (static_cast<uint64_t>(rd()) << 32) ^ rd();
    }());
    unsigned char b[16];
    if (v7) {
        auto ms = static_cast<uint64_t>(std::chrono::duration_cast<std::chrono::milliseconds>(
            std::chrono::system_clock::now().time_since_epoch()).count());
        for (int i = 0; i < 6; ++i) b[i] = static_cast<unsigned char>((ms >> ((5 - i) * 8)) & 0xff);
        for (int i = 6; i < 16; ++i) b[i] = static_cast<unsigned char>(rng() & 0xff);
        b[6] = static_cast<unsigned char>((b[6] & 0x0f) | 0x70);
    } else {
        for (int i = 0; i < 16; ++i) b[i] = static_cast<unsigned char>(rng() & 0xff);
        b[6] = static_cast<unsigned char>((b[6] & 0x0f) | 0x40);
    }
    b[8] = static_cast<unsigned char>((b[8] & 0x3f) | 0x80);
    std::string hex = w_hex_lower(std::string(reinterpret_cast<char*>(b), 16));
    return hex.substr(0, 8) + "-" + hex.substr(8, 4) + "-" + hex.substr(12, 4) + "-" +
           hex.substr(16, 4) + "-" + hex.substr(20, 12);
}

/// Best-effort type name for `reflect.type_of` on non-object values.
inline std::string w_value_type_name(const WValue& v) {
    switch (v.kind) {
        case WValue::Kind::Nil: return "void";
        case WValue::Kind::Bytes: return v.cls;
        case WValue::Kind::Bool: return "bool";
        case WValue::Kind::Int: return "int";
        case WValue::Kind::Float: return "float64";
        case WValue::Kind::Str: return "string";
        case WValue::Kind::Array: return "array";
        case WValue::Kind::Object: return v.cls;
    }
    return "";
}

/// Interface -> implementing class names, populated by generated code.
inline std::map<std::string, std::vector<std::string>>& w_iface_table() {
    static std::map<std::string, std::vector<std::string>> table;
    return table;
}

inline bool w_reflect_is_type(const WValue& v, const std::string& target) {
    if (target == "Any") return true;
    if (target == "void") return v.kind == WValue::Kind::Nil;
    if (target == "bool") return v.kind == WValue::Kind::Bool;
    if (target == "string") return v.kind == WValue::Kind::Str;
    if (target == "float" || target == "float32" || target == "float64" || target == "f32" || target == "f64") {
        return v.kind == WValue::Kind::Float;
    }
    if (target == "int" || target == "int8" || target == "int16" || target == "int32" ||
        target == "int64" || target == "uint" || target == "uint8" || target == "uint16" ||
        target == "uint32" || target == "uint64" || target == "byte" || target == "rune" ||
        target == "i8" || target == "i16" || target == "i32" || target == "i64" ||
        target == "u8" || target == "u16" || target == "u32" || target == "u64") {
        return v.kind == WValue::Kind::Int;
    }
    if (target == "array" || target == "List" || target == "ReadOnlyList") {
        return v.kind == WValue::Kind::Array;
    }
    if (target == "Map" || target == "ReadOnlyMap") {
        return v.kind == WValue::Kind::Object && v.cls == "Map";
    }
    if (target == "Set" || target == "ReadOnlySet") {
        return v.kind == WValue::Kind::Array && v.cls == "Set";
    }
    if (target == "Queue") return v.kind == WValue::Kind::Array && v.cls == "Queue";
    if (target == "json" || target == "Json") {
        return (v.kind == WValue::Kind::Object && v.cls == "Json") ||
               (v.kind == WValue::Kind::Array && v.cls == "JsonArray");
    }
    if (v.kind == WValue::Kind::Object && v.cls == target) return true;
    auto it = w_iface_table().find(target);
    if (it != w_iface_table().end() && v.kind == WValue::Kind::Object) {
        for (const auto& cls : it->second) {
            if (v.cls == cls) return true;
        }
    }
    return false;
}

inline WValue w_sys_result(WValue value, std::string kind = {}, std::string message = {}, std::string path = {}) {
    WValue out = WValue::object("Json");
    auto& fields = *out.obj;
    fields["ok"] = WValue::boolean(kind.empty());
    fields["kind"] = WValue::str(std::move(kind));
    fields["message"] = WValue::str(std::move(message));
    fields["path"] = WValue::str(std::move(path));
    fields["value"] = std::move(value);
    return out;
}

inline WValue w_builtin(const std::string& name, WArgs args) {
    auto text = [&](size_t i) { return i < args.size() ? w_display(args[i]) : std::string(); };
    if (name == "Bytes.New") {
        const auto size = w_as_int(args[0]);
        return WValue::bytes(std::string(size > 0 ? static_cast<size_t>(size) : 0, '\0'));
    }
    if (name == "Bytes.FromString") return WValue::bytes(args[0].s);
    if (name == "Crypto.HexDecodeBytes") return WValue::bytes(w_hex_decode(args[0].s));
    if (name == "Crypto.HexEncode" && args[0].kind == WValue::Kind::Bytes)
        return WValue::str(w_hex_lower(std::string(args[0].buf->view())));
    if (name == "Io.Print" || name == "Io.Println" || name == "Io.Eprintln") {
        std::string out = text(0);
        if (name != "Io.Print") out += "\n";
        if (name == "Io.Eprintln") w_eprint_text(out);
        else w_print_text(out);
        return WValue::nil();
    }
    if (name == "Io.ReadLine") {
        std::string line;
        if (!std::getline(std::cin, line)) return WValue::str("");
        return WValue::str(line);
    }
    if (name == "Io.Flush") { return WValue::nil(); }
    if (name == "Log.Configure") {
        WLoggerState& state = w_logger();
        std::lock_guard<std::mutex> lock(state.mu);
        state.path = args.empty() ? std::string() : text(0);
        state.level = args.size() > 1 ? w_log_normalize(text(1)) : "info";
        state.max_bytes = args.size() > 2 && w_as_int(args[2]) > 0
                              ? w_as_int(args[2])
                              : 10LL * 1024 * 1024;
        state.max_files = args.size() > 3 && w_as_int(args[3]) > 0
                              ? static_cast<int>(w_as_int(args[3]))
                              : 7;
        state.json = false;
        // appender / logger / count-based policy / injected clock survive.
        return WValue::nil();
    }
    if (name == "Log.SetLevel") {
        WLoggerState& state = w_logger();
        std::lock_guard<std::mutex> lock(state.mu);
        state.level = w_log_normalize(text(0));
        return WValue::nil();
    }
    if (name == "Log.SetFormat") {
        WLoggerState& state = w_logger();
        std::lock_guard<std::mutex> lock(state.mu);
        std::string fmt = text(0);
        for (char& c : fmt) c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
        if (fmt == "json") state.json = true;
        else if (fmt == "pattern" || fmt == "text") state.json = false;
        else throw std::runtime_error("unknown log format `" + text(0) +
                                      "` (use pattern, text or json)");
        return WValue::nil();
    }
    if (name == "Log.SetAppender") {
        WLoggerState& state = w_logger();
        std::lock_guard<std::mutex> lock(state.mu);
        std::string ap = text(0);
        if (ap == "console") state.appender = W_LOG_CONSOLE;
        else if (ap == "file") state.appender = W_LOG_FILE;
        else if (ap == "both") state.appender = W_LOG_BOTH;
        else throw std::runtime_error("unknown log appender `" + text(0) +
                                      "` (use console, file or both)");
        return WValue::nil();
    }
    if (name == "Log.SetLogger") {
        WLoggerState& state = w_logger();
        std::lock_guard<std::mutex> lock(state.mu);
        state.logger = text(0);
        return WValue::nil();
    }
    if (name == "Log.SetMaxLines") {
        WLoggerState& state = w_logger();
        std::lock_guard<std::mutex> lock(state.mu);
        state.max_lines = w_as_int(args[0]);
        if (state.max_lines < 0) state.max_lines = 0;
        return WValue::nil();
    }
    if (name == "Log.SetClock") {
        WLoggerState& state = w_logger();
        std::lock_guard<std::mutex> lock(state.mu);
        long long ms = w_as_int(args[0]);
        state.clock_ms = ms < 0 ? -1 : ms;
        return WValue::nil();
    }
    if (name == "Log.Level") {
        WLoggerState& state = w_logger();
        std::lock_guard<std::mutex> lock(state.mu);
        return WValue::str(w_log_upper(state.level));
    }
    if (name == "Log.Flush") return WValue::nil();
    if (name == "Log.Trace" || name == "Log.Debug" || name == "Log.Info" ||
        name == "Log.Warn" || name == "Log.Error") {
        std::string level = w_log_normalize(name.substr(4));
        if (!w_log_enabled(level)) return WValue::nil();
        std::vector<WValue> rest(args.begin() + 1, args.end());
        std::string message = w_log_format(text(0), rest);
        w_log_write(level, message, nullptr);
        return WValue::nil();
    }
    if (name == "Log.InfoFields") {
        w_log_write("info", text(0), args.size() > 1 ? &w_json_raw(args[1]) : nullptr);
        return WValue::nil();
    }
    if (name == "Log.Event") {
        w_log_write(w_log_normalize(text(0)), args.size() > 1 ? text(1) : std::string(),
                    args.size() > 2 ? &w_json_raw(args[2]) : nullptr);
        return WValue::nil();
    }
    if (name == "Math.Abs") return WValue::floating(std::fabs(w_as_double(args[0])));
    if (name == "Math.Sqrt") return WValue::floating(std::sqrt(w_as_double(args[0])));
    if (name == "Math.Floor") return WValue::floating(std::floor(w_as_double(args[0])));
    if (name == "Math.Ceil") return WValue::floating(std::ceil(w_as_double(args[0])));
    if (name == "Math.Round") return WValue::floating(std::round(w_as_double(args[0])));
    if (name == "Math.Sin") return WValue::floating(std::sin(w_as_double(args[0])));
    if (name == "Math.Cos") return WValue::floating(std::cos(w_as_double(args[0])));
    if (name == "Math.Tan") return WValue::floating(std::tan(w_as_double(args[0])));
    if (name == "Math.Log") return WValue::floating(std::log(w_as_double(args[0])));
    if (name == "Math.Exp") return WValue::floating(std::exp(w_as_double(args[0])));
    if (name == "Math.Atan2") return WValue::floating(std::atan2(w_as_double(args[0]), w_as_double(args[1])));
    if (name == "Math.Pow") return WValue::floating(std::pow(w_as_double(args[0]), w_as_double(args[1])));
    if (name == "Math.Min") return WValue::floating(std::min(w_as_double(args[0]), w_as_double(args[1])));
    if (name == "Math.Max") return WValue::floating(std::max(w_as_double(args[0]), w_as_double(args[1])));
    if (name == "Math.Iabs") return WValue::integer(std::llabs(w_as_int(args[0])));
    if (name == "Math.Imin") return WValue::integer(std::min(w_as_int(args[0]), w_as_int(args[1])));
    if (name == "Math.Imax") return WValue::integer(std::max(w_as_int(args[0]), w_as_int(args[1])));
    if (name == "Math.Pi") return WValue::floating(3.14159265358979323846);
    if (name == "Math.Random") {
        static std::mt19937_64 rng(std::random_device{}());
        return WValue::floating(std::uniform_real_distribution<double>(0.0, 1.0)(rng));
    }
    if (name == "Time.NowMs") {
        auto now = std::chrono::system_clock::now().time_since_epoch();
        return WValue::integer(std::chrono::duration_cast<std::chrono::milliseconds>(now).count());
    }
    if (name == "Time.SleepMs") {
        std::this_thread::sleep_for(std::chrono::milliseconds(std::max<long long>(0, w_as_int(args[0]))));
        return WValue::nil();
    }
    if (name == "Thread.Id") {
        return WValue::integer(w_worker_id);
    }
    if (name == "Thread.AvailableParallelism") {
        return WValue::integer(static_cast<long long>(w_pool_size()));
    }
    if (name == "Thread.YieldNow") {
        std::this_thread::yield();
        return WValue::nil();
    }
    if (name == "Channel.Create" || name == "Channel.Buffered") {
        return w_channel_new(args.empty() ? 1 : w_as_int(args[0]));
    }
    if (name == "Channel.Unlimited") return w_channel_new(1000000);
    if (name == "Channel.Rendezvous") return w_channel_new(1);
    if (name == "Channel.Select") {
        if (args.empty() || args[0].kind != WValue::Kind::Array) {
            throw std::runtime_error("channel.select expects an array of channels");
        }
        for (size_t i = 0; i < args[0].arr->size(); ++i) {
            if (w_channel_ready((*args[0].arr)[i])) {
                return WValue::integer(static_cast<long long>(i));
            }
        }
        return WValue::integer(-1);
    }
    if (name == "Cancel.Token") return w_token_new();
    if (name == "Task.Launch" || name == "Task.LaunchWith") {
        throw std::runtime_error(
            "task.launch must receive a named function in AOT; pass `worker` directly, not a closure");
    }
    if (name == "Random.Int") {
        static std::mt19937_64 rng(std::random_device{}());
        long long lo = w_as_int(args[0]);
        long long hi = w_as_int(args[1]);
        if (hi <= lo) return WValue::integer(lo);
        return WValue::integer(std::uniform_int_distribution<long long>(lo, hi - 1)(rng));
    }
    if (name == "Random.Float") {
        static std::mt19937_64 rng(std::random_device{}());
        return WValue::floating(std::uniform_real_distribution<double>(0.0, 1.0)(rng));
    }
    if (name == "Len") {
        const auto& v = w_json_raw(args[0]);
        if (v.kind == WValue::Kind::Array) return WValue::integer(static_cast<long long>(v.arr->size()));
        if (v.kind == WValue::Kind::Str) return WValue::integer(w_char_count(v.s));
        if (v.kind == WValue::Kind::Object) return WValue::integer(static_cast<long long>(v.obj->size()));
        if (args[0].json_root) return WValue::integer(0);
        throw std::runtime_error("len() expects a string, array, map or object");
    }
    if (name == "ToString") return WValue::str(text(0));
    if (name == "ParseI32" || name == "ParseI64") return WValue::integer(w_as_int(args[0]));
    if (name == "ParseF64") return WValue::floating(w_as_double(args[0]));
    if (name == "Net.TcpListen") return WValue::integer(w_net_tcp_listen(text(0)));
    if (name == "Net.TcpAccept") return WValue::integer(w_net_tcp_accept(w_as_int(args[0])));
    if (name == "Net.TcpConnect") return WValue::integer(w_net_tcp_connect(text(0)));
    if (name == "Net.TcpSend") return WValue::integer(w_net_tcp_send(w_as_int(args[0]), text(1)));
    if (name == "Net.TcpSendBytes" || name == "Net.TcpRecvInto") {
        if (args[1].kind != WValue::Kind::Bytes)
            throw std::runtime_error("expected byte[] or memview");
        const auto& b = *args[1].buf;
        const auto id = w_as_int(args[0]);
        if (name == "Net.TcpSendBytes") return WValue::integer(w_net_tcp_send(id, b.view()));
        const auto off = w_as_int(args[2]), len = w_as_int(args[3]);
        if (off < 0 || len < 0 || len > 0x7fffffff || static_cast<size_t>(off) > b.length ||
            static_cast<size_t>(len) > b.length - static_cast<size_t>(off))
            throw std::runtime_error("net.tcp_recv_into: range out of bounds");
        auto handle = w_net_handle(id);
        if (!len) return WValue::integer(0);
        int n = static_cast<int>(recv(handle->fd, b.data() + off, static_cast<int>(len), 0));
        if (n < 0) throw std::runtime_error("net.tcp_recv_into: " + w_net_error());
        return WValue::integer(n);
    }
    if (name == "Net.TcpSendHex") return WValue::integer(w_net_tcp_send(w_as_int(args[0]), w_hex_decode(text(1))));
    if (name == "Net.TcpRecv") return WValue::str(w_net_tcp_recv(w_as_int(args[0]), w_as_int(args[1])));
    if (name == "Net.TcpRecvHex") return WValue::str(w_hex_lower(w_net_tcp_recv(w_as_int(args[0]), w_as_int(args[1]))));
    if (name == "Net.UdpBind") return WValue::integer(w_net_udp_bind(text(0)));
    if (name == "Net.UdpSend") return WValue::integer(w_net_udp_send(w_as_int(args[0]), text(1), text(2)));
    if (name == "Net.UdpRecv") return WValue::str(w_net_udp_recv(w_as_int(args[0]), w_as_int(args[1])));
    if (name == "Net.SetTimeout") { w_net_set_timeout(w_as_int(args[0]), w_as_int(args[1])); return WValue::nil(); }
    if (name == "Net.LocalAddr") return WValue::str(w_net_local_addr(w_as_int(args[0])));
    if (name == "Net.PeerAddr") return WValue::str(w_net_peer_addr(w_as_int(args[0])));
    if (name == "Net.Close" || name == "WebsocketDisconnect") { w_net_close(w_as_int(args[0])); return WValue::nil(); }
    if (name == "WebsocketListen") return WValue::integer(w_ws_listen(text(0)));
    if (name == "WebsocketAccept") return WValue::integer(w_ws_accept(w_as_int(args[0])));
    if (name == "WebsocketConnect") return WValue::integer(w_ws_connect(text(0)));
    if (name == "WebsocketSend") { w_ws_send(w_as_int(args[0]), text(1)); return WValue::nil(); }
    if (name == "WebsocketRecv") return WValue::str(w_ws_recv(w_as_int(args[0])));
    if (name == "Panic") throw std::runtime_error(text(0));
    if (name == "Assert") {
        if (!w_truth(args[0])) throw std::runtime_error("assertion failed");
        return WValue::nil();
    }
    if (name == "AssertEq") {
        if (!w_equal(args[0], args[1])) {
            throw std::runtime_error("assertion failed: `" + w_display(args[0]) + "` != `" + w_display(args[1]) + "`");
        }
        return WValue::nil();
    }
    if (name == "AssertNe") {
        if (w_equal(args[0], args[1])) {
            throw std::runtime_error("assertion failed: `" + w_display(args[0]) + "` == `" + w_display(args[1]) + "`");
        }
        return WValue::nil();
    }
    if (name == "List.New" || name == "Set.New" || name == "Queue.New") {
        WValue out = WValue::array();
        out.cls = name == "Set.New" ? "Set" : (name == "Queue.New" ? "Queue" : "List");
        return out;
    }
    if (name == "Json.Parse") return w_json_parse(text(0));
    if (name == "Json.Set") {
        if (!args[0].json_root) throw std::runtime_error("uninitialized json root");
        w_json_set(*args[0].json_root, text(1), w_json_raw(args[2]));
        return WValue::nil();
    }
    if (name.rfind("Json.", 0) == 0 && !args.empty()) {
        const auto& doc = w_json_raw(args[0]);
        if (name == "Json.Stringify") return WValue::str(w_json_write(doc, 0, 0));
        if (name == "Json.Pretty") return WValue::str(w_json_write(doc, 2, 0));
        if (name == "Json.Get" || name == "Json.Has" || name == "Json.Remove") {
            WValue out;
            const bool hit = w_json_lookup(doc, text(1), out, name == "Json.Remove");
            if (name == "Json.Has") return WValue::boolean(hit);
            if (name == "Json.Get" && hit) return w_json_snapshot(out);
            return WValue::nil();
        }
        if (name == "Json.AsString") {
            if (doc.is_nil()) return WValue::str("");
            if (doc.kind == WValue::Kind::Str) return doc;
            return WValue::str(w_json_write(doc, 0, 0));
        }
        if (name == "Json.AsI64") return WValue::integer(w_as_int(doc));
        if (name == "Json.AsF64") return WValue::floating(w_as_double(doc));
        if (name == "Json.AsBool") {
            if (doc.kind == WValue::Kind::Bool) return doc;
            if (doc.kind == WValue::Kind::Int) return WValue::boolean(doc.i != 0);
            throw std::runtime_error("json value is not a bool");
        }
        if (name == "Json.Type") {
            if (doc.is_nil()) return WValue::str("null");
            if (doc.kind == WValue::Kind::Bool) return WValue::str("bool");
            if (doc.kind == WValue::Kind::Int) return WValue::str("int");
            if (doc.kind == WValue::Kind::Float) return WValue::str("float");
            if (doc.kind == WValue::Kind::Str) return WValue::str("string");
            if (doc.kind == WValue::Kind::Array) return WValue::str("array");
            return WValue::str("object");
        }
        if (name == "Json.Len") {
            if (doc.kind == WValue::Kind::Array) return WValue::integer(static_cast<long long>(doc.arr->size()));
            if (doc.kind == WValue::Kind::Object) return WValue::integer(static_cast<long long>(doc.obj->size()));
            if (doc.kind == WValue::Kind::Str) return WValue::integer(w_char_count(doc.s));
            return WValue::integer(0);
        }
        if (name == "Json.Keys") {
            WValue out = WValue::array();
            if (doc.kind == WValue::Kind::Object) {
                for (const auto& kv : *doc.obj) out.arr->push_back(WValue::str(kv.first));
            } else if (doc.kind == WValue::Kind::Array) {
                for (size_t i = 0; i < doc.arr->size(); ++i) out.arr->push_back(WValue::str(std::to_string(i)));
            }
            return out;
        }
        if (name == "Json.Push") {
            if (doc.kind != WValue::Kind::Array) throw std::runtime_error("json.push requires an array");
            doc.arr->push_back(w_json_snapshot(w_json_raw(args[1])));
            return WValue::nil();
        }
        if (name == "Json.Put") {
            if (doc.kind != WValue::Kind::Object) throw std::runtime_error("json.put requires an object");
            auto snapshot = w_json_snapshot(w_json_raw(args[2]));
            (*doc.obj)[text(1)] = std::move(snapshot);
            return WValue::nil();
        }
    }
    if (name == "Json.Array") return WValue::array();
    if (name == "Json.Object") return WValue::object("Json");
    if (name == "Json.Null") return WValue::nil();
    if (name == "Json.FromString") return args[0];
    if (name == "Json.FromI64") return WValue::integer(w_as_int(args[0]));
    if (name == "Json.FromF64") return WValue::floating(w_as_double(args[0]));
    if (name == "Json.FromBool") return WValue::boolean(args[0].kind == WValue::Kind::Bool && args[0].b);
    if (name == "Yaml.Parse") return w_yaml_parse(text(0));
    if (name == "Yaml.Stringify") return WValue::str(w_json_write(w_json_raw(args[0]), 0, 0));
    if (name == "Map.New") return WValue::object("Map");
    if (name == "Os.Args") return w_args_array();
    if (name == "Reflect.Kind") return WValue::str(w_meta_kind(text(0)));
    if (name == "Reflect.Fields") return w_meta_fields(text(0));
    if (name == "Reflect.Annotations") return w_meta_annotations(text(0));
    if (name == "Reflect.Has") return WValue::boolean(w_meta_has(text(0), text(1)));
    if (name == "Reflect.Get") return WValue::str(w_meta_get(text(0), text(1), text(2)));
    if (name == "Reflect.FieldType") return WValue::str(w_meta_field_type(text(0), text(1)));
    if (name == "Reflect.FieldAnnotations") return w_meta_field_annotations(text(0), text(1));
    if (name == "Reflect.FieldGet") {
        return WValue::str(w_meta_field_get(text(0), text(1), text(2), text(3)));
    }
    if (name == "Reflect.New") return w_meta_new(text(0));
    if (name == "Reflect.TypeOf") return WValue::str(w_value_type_name(args[0]));
    if (name == "Reflect.IsType") {
        return WValue::boolean(w_reflect_is_type(args[0], text(1)));
    }
    if (name == "Reflect.FieldSet") {
        if (args[0].kind != WValue::Kind::Object) throw std::runtime_error("reflect.field_set expects an object");
        auto& fields = *args[0].obj;
        auto it = fields.find(text(1));
        if (it == fields.end()) return WValue::boolean(false);
        w_field_set_checked(args[0], text(1), args[2]);
        return WValue::boolean(true);
    }
    if (name == "Os.Platform") {
#if defined(_WIN32)
        return WValue::str("windows");
#elif defined(__APPLE__)
        return WValue::str("macos");
#else
        return WValue::str("linux");
#endif
    }
    if (name == "Fs.Exists") return WValue::boolean(std::filesystem::exists(text(0)));
    if (name == "Fs.ReadToString") {
        std::ifstream in(text(0), std::ios::binary);
        std::ostringstream out;
        out << in.rdbuf();
        return WValue::str(out.str());
    }
    if (name == "Fs.WriteString") {
        std::ofstream out(text(0), std::ios::binary);
        out << text(1);
        return WValue::nil();
    }
    if (name == "Fs.Cwd") return WValue::str(std::filesystem::current_path().string());
    if (name == "Uuid.New") return WValue::str(w_uuid_string(false));
    if (name == "Uuid.V7") return WValue::str(w_uuid_string(true));
    if (name == "Crypto.Sha256") return WValue::str(w_sha256_hex(text(0)));
    if (name == "Crypto.Sha1") return WValue::str(w_sha1_hex(text(0)));
    if (name == "Crypto.Sha1Hex") return WValue::str(w_hex_lower(w_sha1_raw(w_hex_decode(text(0)))));
    if (name == "Crypto.Sha256Hex") return WValue::str(w_hex_lower(w_sha256_raw(w_hex_decode(text(0)))));
    if (name == "Crypto.HmacSha256Hex") {
        return WValue::str(w_hex_lower(w_hmac_sha256_raw(w_hex_decode(text(0)), w_hex_decode(text(1)))));
    }
    if (name == "Crypto.Pbkdf2Sha256Hex") {
        return WValue::str(w_hex_lower(w_pbkdf2_sha256_raw(
            w_hex_decode(text(0)), w_hex_decode(text(1)), static_cast<int>(w_as_int(args[2])))));
    }
    if (name == "Crypto.Sha512") return WValue::str(w_sha512_hex(text(0)));
    if (name == "Crypto.HmacSha256") return WValue::str(w_hmac_sha256_hex(text(0), text(1)));
    if (name == "Crypto.Pbkdf2Sha256") return WValue::str(w_pbkdf2_sha256_hex(text(0), text(1), static_cast<int>(w_as_int(args[2]))));
    if (name == "Crypto.Base64Encode") return WValue::str(w_base64_encode(text(0)));
    if (name == "Crypto.Base64Decode") return WValue::str(w_base64_decode(text(0)));
    if (name == "Crypto.HexEncode") return WValue::str(w_hex_lower(text(0)));
    if (name == "Crypto.HexDecode") return WValue::str(w_hex_decode(text(0)));
    if (name == "Compress.GzipBase64") return WValue::str(w_base64_encode(w_gzip_encode(text(0))));
    if (name == "Compress.GunzipBase64") return WValue::str(w_gzip_decode(w_base64_decode(text(0))));
    if (name == "Compress.ZlibBase64") return WValue::str(w_base64_encode(w_zlib_encode(text(0))));
    if (name == "Compress.UnzlibBase64") return WValue::str(w_zlib_decode(w_base64_decode(text(0))));
    if (name == "Http.Method") return WValue::str(w_http_request_method(text(0)));
    if (name == "Http.Path") return WValue::str(w_http_request_path(text(0)));
    if (name == "Http.Query") return WValue::str(w_http_request_query(text(0)));
    if (name == "Http.Header") return WValue::str(w_http_request_header(text(0), text(1)));
    if (name == "Http.Response") return WValue::str(w_http_response_text(static_cast<int>(w_as_int(args[0])), text(1), text(2)));
    if (name == "Http.Get") return w_http_json(text(0), "GET", "");
    if (name == "Http.Post") return w_http_json(text(0), "POST", text(1));
    throw std::runtime_error("builtin `" + name + "` is not implemented by the wang2cpp runtime yet");
}

struct WPool {
    std::mutex mu;
    std::condition_variable cv;
    std::condition_variable done_cv;
    std::queue<std::function<void()>> jobs;
    std::vector<std::thread> workers;
    std::atomic<long long> pending{0};
    bool started = false;

    void start() {
        if (started) return;
        started = true;
        unsigned count = std::thread::hardware_concurrency();
        if (count == 0) count = 1;
        for (unsigned i = 0; i < count; ++i) {
            workers.emplace_back([this, i]() {
                w_worker_id = static_cast<long long>(i) + 2;
                for (;;) {
                    std::function<void()> job;
                    {
                        std::unique_lock<std::mutex> lock(mu);
                        cv.wait(lock, [this]() { return !jobs.empty(); });
                        job = std::move(jobs.front());
                        jobs.pop();
                    }
                    try {
                        job();
                    } catch (const std::exception& e) {
                        w_write_raw(2, std::string("[wang] goroutine failed: ") + e.what() + "\n");
                    } catch (...) {
                        w_write_raw(2, "[wang] goroutine failed\n");
                    }
                    if (pending.fetch_sub(1, std::memory_order_acq_rel) == 1) {
                        std::lock_guard<std::mutex> lock(mu);
                        done_cv.notify_all();
                    }
                }
            });
        }
    }

    size_t size() const { return workers.size(); }
};

inline WPool& w_pool_state() {
    static WPool* pool = new WPool();
    return *pool;
}

inline WPool& w_pool() {
    auto& pool = w_pool_state();
    static std::once_flag once;
    std::call_once(once, [](WPool& p) { p.start(); }, pool);
    return pool;
}

inline size_t w_pool_size() { return w_pool().size(); }

inline void w_spawn(std::function<void()> fn) {
    auto& pool = w_pool();
    pool.pending.fetch_add(1, std::memory_order_acq_rel);
    {
        std::lock_guard<std::mutex> lock(pool.mu);
        pool.jobs.push(std::move(fn));
    }
    pool.cv.notify_one();
}

inline WValue w_task_launch_with(std::shared_ptr<std::atomic<bool>> flag,
                                 std::function<void()> fn) {
    auto state = std::make_shared<WTaskState>();
    state->flag = std::move(flag);
    WValue handle = w_task_new(state);
    w_spawn([state, fn = std::move(fn)]() mutable {
        w_task_cancel_flag = state->flag;
        bool cancelled = false;
        try {
            fn();
        } catch (const WCancelled&) {
            cancelled = true;
        } catch (const std::exception& e) {
            cancelled = state->flag->load(std::memory_order_acquire);
            if (!cancelled) w_write_raw(2, std::string("[wang] task failed: ") + e.what() + "\n");
        } catch (...) {
            cancelled = state->flag->load(std::memory_order_acquire);
            if (!cancelled) w_write_raw(2, "[wang] task failed\n");
        }
        w_task_cancel_flag.reset();
        {
            std::lock_guard<std::mutex> lock(state->mu);
            state->cancelled = cancelled || state->flag->load(std::memory_order_acquire);
            state->done = true;
        }
        state->cv.notify_all();
    });
    return handle;
}

inline WValue w_task_launch(std::function<void()> fn) {
    return w_task_launch_with(std::make_shared<std::atomic<bool>>(false), std::move(fn));
}

inline WValue w_task_launch_with(WValue token, std::function<void()> fn) {
    return w_task_launch_with(w_token_flag(token), std::move(fn));
}

inline void w_join_all() {
    // The entry wrapper joins on every exit, including single-thread Web
    // targets. Only scheduling work or querying worker count starts workers.
    auto& pool = w_pool_state();
    if (pool.pending.load(std::memory_order_acquire) == 0) return;
    std::unique_lock<std::mutex> lock(pool.mu);
    pool.done_cv.wait(lock, [&pool]() {
        return pool.pending.load(std::memory_order_acquire) == 0;
    });
}

inline std::vector<std::string> w_args;
#ifdef _WIN32
inline std::string w_utf8_from_wide(const wchar_t* value) {
    const int n = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, value, -1, nullptr, 0, nullptr, nullptr);
    if (!n) throw std::runtime_error("invalid Unicode text");
    std::string text(static_cast<size_t>(n), '\0');
    if (!WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, value, -1, text.data(), n, nullptr, nullptr))
        throw std::runtime_error("cannot convert Unicode text");
    text.pop_back();
    return text;
}
#endif
#ifdef _MSC_VER
inline void w_set_args(int argc, wchar_t** argv) {
    w_args.clear();
    for (int i = 1; i < argc; ++i) w_args.push_back(w_utf8_from_wide(argv[i]));
}
#endif
inline void w_set_args(int argc, char** argv) {
    w_args.clear();
    for (int i = 1; i < argc; ++i) w_args.push_back(argv[i]);
}
inline WValue w_args_array() {
    WValue out = WValue::array();
    for (const auto& arg : w_args) out.arr->push_back(WValue::str(arg));
    return out;
}

}  // namespace wang
