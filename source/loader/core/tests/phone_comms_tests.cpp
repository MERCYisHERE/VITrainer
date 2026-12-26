#include <vise/phone_comms.hpp>

#include <csignal>
#include <cstdint>
#include <cstdio>
#include <cstring>

namespace {

using namespace vise::core;

#define CHECK(expr)                                                         \
    do {                                                                    \
        if (!(expr)) {                                                      \
            std::fprintf(stderr, "%s:%d: %s\n", __func__, __LINE__, #expr); \
            return 1;                                                       \
        }                                                                   \
    } while (false)

struct Mock {
    int hint_calls = 0;
    uint64_t hint_picture = 0;
    uint32_t hint_duration = 0;
    int feed_calls = 0;
    int label_sets = 0;
    int label_clears = 0;
    int add_calls = 0;
    int undo_calls = 0;
    int show_calls = 0;
    int update_calls = 0;
    int end_calls = 0;
    int faults = 0;
    bool undo_fail = false;
    bool saw_fault = false;
    uint32_t last_style = 0u;
    uint32_t hint_contact = 0u;
    uint32_t last_label = 0u;
    uint32_t last_screen = 0u;
    uint32_t screen_id = 40u;
    uint64_t last_icon = 1u;
    int32_t last_state = -1;
    const char* fault_step = nullptr;
    char last_title[64] = {};
    char last_body[64] = {};
    char last_caller[64] = {};
    char last_status[64] = {};
    char last_label_text[64] = {};
    uint32_t slots[16] = {};
    uint32_t slot_count = 0u;
    uint32_t labels[16] = {};
    uint32_t label_count = 0u;
};

Mock* g_fault_mock = nullptr;

void copy_cap(char* dst, std::size_t cap, const char* src)
{
    if (!dst || cap == 0u)
        return;
    dst[0] = '\0';
    if (!src)
        return;
    std::snprintf(dst, cap, "%s", src);
}

uint32_t hint_ok(void* user, uint32_t contact, const char* title, const char* body, uint32_t style,
                 uint64_t picture, uint32_t duration)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->hint_calls;
    mock->hint_contact = contact;
    mock->hint_picture = picture;
    mock->hint_duration = duration;
    mock->last_style = style;
    copy_cap(mock->last_title, sizeof(mock->last_title), title);
    copy_cap(mock->last_body, sizeof(mock->last_body), body);
    return 10u;
}

uint32_t feed_ok(void* user, uint32_t, const char* title, const char* body, uint32_t style, uint64_t, uint32_t)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->feed_calls;
    mock->last_style = style;
    copy_cap(mock->last_title, sizeof(mock->last_title), title);
    copy_cap(mock->last_body, sizeof(mock->last_body), body);
    return 20u;
}

bool set_label(void* user, uint32_t hash, const char* text)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->label_sets;
    mock->last_label = hash;
    copy_cap(mock->last_label_text, sizeof(mock->last_label_text), text);
    if (mock->label_count < 16u)
        mock->labels[mock->label_count++] = hash;
    return true;
}

bool clear_label(void* user, uint32_t hash)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->label_clears;
    for (uint32_t i = 0u; i < mock->label_count; ++i) {
        if (mock->labels[i] != hash)
            continue;
        mock->labels[i] = mock->labels[mock->label_count - 1u];
        --mock->label_count;
        break;
    }
    return true;
}

bool clear_label_false(void* user, uint32_t hash)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->label_clears;
    (void)hash;
    return false;
}

bool add_stock(void* user, uint32_t hash)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->add_calls;
    if (mock->slot_count < 16u)
        mock->slots[mock->slot_count++] = hash;
    return true;
}

bool undo_stock(void* user, uint32_t hash)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->undo_calls;
    if (mock->undo_fail)
        return false;
    for (uint32_t i = 0u; i < mock->slot_count; ++i) {
        if (mock->slots[i] != hash)
            continue;
        mock->slots[i] = mock->slots[mock->slot_count - 1u];
        --mock->slot_count;
        return true;
    }
    return false;
}

uint32_t call_show(void* user, const char* caller, const char* status, uint64_t icon)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->show_calls;
    mock->last_icon = icon;
    copy_cap(mock->last_caller, sizeof(mock->last_caller), caller);
    copy_cap(mock->last_status, sizeof(mock->last_status), status);
    return mock->screen_id;
}

bool call_update(void* user, uint32_t screen_id, const char* caller, const char* status, int32_t state)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->update_calls;
    mock->last_screen = screen_id;
    mock->last_state = state;
    copy_cap(mock->last_caller, sizeof(mock->last_caller), caller);
    copy_cap(mock->last_status, sizeof(mock->last_status), status);
    return true;
}

bool call_end(void* user, uint32_t screen_id)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->end_calls;
    mock->last_screen = screen_id;
    return true;
}

void trigger_fault()
{
#if defined(_WIN32)
    const volatile uintptr_t addr = 0x40u;
    *reinterpret_cast<volatile int*>(addr) = 1;
#else
    std::raise(SIGSEGV);
#endif
}

uint32_t hint_fault(void* user, uint32_t, const char*, const char*, uint32_t, uint64_t, uint32_t)
{
    auto* mock = static_cast<Mock*>(user);
    ++mock->hint_calls;
    trigger_fault();
    return 1u;
}

void note_fault(const char* step, const void*, const FaultReport& report) noexcept
{
    if (!g_fault_mock)
        return;
    ++g_fault_mock->faults;
    g_fault_mock->fault_step = step;
    g_fault_mock->saw_fault = report.faulted;
}

PhoneCommsHooks hooks_of(Mock& mock)
{
    PhoneCommsHooks hooks{};
    hooks.user = &mock;
    hooks.post_hint = &hint_ok;
    hooks.post_feed = &feed_ok;
    hooks.set_label = &set_label;
    hooks.clear_label = &clear_label;
    hooks.call_show = &call_show;
    hooks.call_update = &call_update;
    hooks.call_end = &call_end;
    return hooks;
}

bool has_slot(const Mock& mock, uint32_t hash)
{
    for (uint32_t i = 0u; i < mock.slot_count; ++i) {
        if (mock.slots[i] == hash)
            return true;
    }
    return false;
}

bool has_label(const Mock& mock, uint32_t hash)
{
    for (uint32_t i = 0u; i < mock.label_count; ++i) {
        if (mock.labels[i] == hash)
            return true;
    }
    return false;
}

int test_notify()
{
    Mock mock;
    PhoneCommsNative native;
    phone_comms_set_hooks(native, hooks_of(mock));

    uint32_t id = 0u;
    CHECK(phone_notify(native, 0u, "Lucia", "Hi", "Come over", 0u, id) == VISE_OK);
    CHECK(id != 0u);
    CHECK(joaat("Lucia") == joaat("lucia"));
    PhoneNoticeInfo info{};
    CHECK(phone_comms_notification_at(native, 0u, info));
    CHECK(info.contact == joaat("lucia"));
    CHECK(info.hint_id == 10u);
    CHECK(info.feed_id == 20u);
    CHECK(std::strcmp(info.sender, "Lucia") == 0);
    CHECK(std::strcmp(info.body, "Come over") == 0);
    CHECK(std::strcmp(mock.last_title, "Hi") == 0);
    CHECK(mock.add_calls == 0);

    id = 0u;
    CHECK(phone_notify(native, 0x11u, "Other", "", "Ping", phone_notify_sms, id) == VISE_OK);
    CHECK(phone_comms_notification_at(native, 1u, info));
    CHECK(info.contact == 0x11u);
    CHECK(mock.hint_contact == info.contact);
    CHECK(std::strcmp(mock.last_title, "Other") == 0);

    id = 0u;
    CHECK(phone_notify(native, 0x22u, "", "", "Quiet", phone_notify_silent | phone_notify_label, id) ==
          VISE_OK);
    CHECK(mock.hint_calls == 2);
    CHECK(mock.feed_calls == 2);
    CHECK(mock.label_sets == 1);
    CHECK(mock.last_label == 0x22u);
    CHECK(std::strcmp(mock.last_label_text, "Quiet") == 0);
    CHECK(phone_comms_notification_at(native, 2u, info));
    CHECK(info.label_hash == 0x22u);
    CHECK(info.hint_id == 0u);

    id = 99u;
    CHECK(phone_notify(native, 1u, "A", "T", "", 0u, id) == VISE_ERR_INVALID_ARG);
    CHECK(id == 0u);
    CHECK(phone_notify(native, 1u, "A", "T", "   ", 0u, id) == VISE_ERR_INVALID_ARG);
    CHECK(phone_notify(native, 1u, "A", "T", "Body", 0x10u, id) == VISE_ERR_INVALID_ARG);
    CHECK(phone_notify(native, 0u, "", "", "Body", 0u, id) == VISE_ERR_INVALID_ARG);
    CHECK(phone_notify(native, 1u, "A", "T", nullptr, 0u, id) == VISE_ERR_INVALID_ARG);
    CHECK(mock.add_calls == 0);
    CHECK(phone_comms_notification_count(native) == 3u);
    return 0;
}

int test_notify_cap()
{
    Mock mock;
    PhoneCommsNative native;
    PhoneCommsHooks hooks = hooks_of(mock);
    hooks.add_stock_message = &add_stock;
    hooks.undo_stock_message = &undo_stock;
    phone_comms_set_hooks(native, hooks);
    uint32_t first = 0u;
    for (uint32_t i = 0u; i < phone_comms_max_notifications; ++i) {
        uint32_t id = 0u;
        CHECK(phone_notify(native, 1u, "A", "T", "Body", phone_notify_silent, id) == VISE_OK);
        if (i == 0u)
            first = id;
    }
    uint32_t extra = 7u;
    CHECK(phone_notify(native, 1u, "A", "T", "Body", phone_notify_silent, extra) ==
          VISE_ERR_OUT_OF_MEMORY);
    CHECK(extra == 0u);
    CHECK(phone_comms_notification_count(native) == phone_comms_max_notifications);
    PhoneNoticeInfo info{};
    CHECK(phone_comms_notification_at(native, 0u, info));
    CHECK(info.id == first);
    CHECK(mock.add_calls == 0);
    return 0;
}

int test_sms_thread()
{
    Mock mock;
    PhoneCommsNative native;
    phone_comms_set_hooks(native, hooks_of(mock));
    const uint32_t contact = 0xA1u;
    uint32_t id = 0u;
    CHECK(phone_sms_send(native, contact, "Hey", static_cast<int32_t>(phone_sms_incoming), 0u, id) ==
          VISE_OK);
    CHECK(phone_sms_send(native, contact, "You there", static_cast<int32_t>(phone_sms_incoming), 0u,
                         id) == VISE_OK);
    CHECK(phone_sms_send(native, contact, "Yes", static_cast<int32_t>(phone_sms_outgoing), 0u, id) ==
          VISE_OK);
    CHECK(phone_comms_unread(native, contact) == 2u);
    CHECK(phone_comms_message_count(native, contact) == 3u);
    PhoneSmsInfo message{};
    CHECK(phone_comms_message_at(native, contact, 0u, message));
    CHECK(message.direction == phone_sms_incoming);
    CHECK(std::strcmp(message.body, "Hey") == 0);
    CHECK(phone_comms_message_at(native, contact, 2u, message));
    CHECK(message.direction == phone_sms_outgoing);
    CHECK(std::strcmp(message.body, "Yes") == 0);

    int32_t count = -1;
    CHECK(phone_sms_set_replies(native, contact, "Yes\nNo\nLater", count) == VISE_OK);
    CHECK(count == 3);
    char reply[64] = {};
    CHECK(phone_comms_reply_at(native, contact, 1u, reply, sizeof(reply)));
    CHECK(std::strcmp(reply, "No") == 0);
    CHECK(phone_comms_select_reply(native, contact, 1u));
    CHECK(phone_comms_unread(native, contact) == 2u);
    CHECK(phone_comms_message_count(native, contact) == 4u);
    CHECK(phone_comms_message_at(native, contact, 3u, message));
    CHECK(message.direction == phone_sms_outgoing);
    CHECK(std::strcmp(message.body, "No") == 0);

    int32_t picked = 0;
    uint32_t unread = 9u;
    CHECK(phone_sms_poll_reply(native, contact, -1, picked, unread) == VISE_OK);
    CHECK(picked == 1);
    CHECK(unread == 2u);
    CHECK(phone_comms_unread(native, contact) == 0u);
    CHECK(phone_sms_poll_reply(native, contact, -1, picked, unread) == VISE_OK);
    CHECK(picked == -1);

    CHECK(!phone_comms_select_reply(native, contact, 99u));
    CHECK(phone_comms_message_count(native, contact) == 4u);

    count = 0;
    CHECK(phone_sms_set_replies(native, contact, "Yes\n", count) == VISE_ERR_INVALID_ARG);
    CHECK(count == -1);
    CHECK(phone_comms_reply_count(native, contact) == 3u);
    char nine[] = "1\n2\n3\n4\n5\n6\n7\n8\n9";
    CHECK(phone_sms_set_replies(native, contact, nine, count) == VISE_ERR_INVALID_ARG);
    char long_line[80] = {};
    std::memset(long_line, 'a', 64u);
    CHECK(phone_sms_set_replies(native, contact, long_line, count) == VISE_ERR_INVALID_ARG);
    CHECK(phone_comms_reply_count(native, contact) == 3u);
    char ok_line[80] = {};
    std::memset(ok_line, 'b', 63u);
    CHECK(phone_sms_set_replies(native, contact, ok_line, count) == VISE_OK);
    CHECK(count == 1);
    CHECK(phone_comms_reply_at(native, contact, 0u, reply, sizeof(reply)));
    CHECK(std::strlen(reply) == 63u);
    CHECK(phone_sms_set_replies(native, contact, "", count) == VISE_OK);
    CHECK(count == 0);
    CHECK(phone_comms_reply_count(native, contact) == 0u);

    int32_t none = 0;
    CHECK(phone_sms_set_replies(native, 0xB2u, "", none) == VISE_OK);
    CHECK(none == 0);
    CHECK(phone_comms_thread_count(native) == 1u);

    CHECK(phone_sms_send(native, 0u, "Nope", 0, 0u, id) == VISE_ERR_INVALID_ARG);
    CHECK(phone_sms_send(native, contact, "Nope", 2, 0u, id) == VISE_ERR_INVALID_ARG);
    int32_t missing = 0;
    uint32_t missing_unread = 4u;
    CHECK(phone_sms_poll_reply(native, 0xB3u, -1, missing, missing_unread) == VISE_OK);
    CHECK(missing == -1);
    CHECK(missing_unread == 0u);
    return 0;
}

int test_sms_native_select()
{
    Mock mock;
    PhoneCommsNative native;
    NativeRegistry registry;
    CHECK(register_phone_comms(registry, native) == VISE_OK);
    phone_comms_set_hooks(native, hooks_of(mock));
    const uint32_t contact = 5u;
    uint32_t id = 0u;
    CHECK(phone_sms_send(native, contact, "In", 0, 0u, id) == VISE_OK);
    int32_t count = -1;
    CHECK(phone_sms_set_replies(native, contact, "Yes\nNo", count) == VISE_OK);

    NativeCallContext ctx;
    ctx.push_u64(contact);
    ctx.push_i32(1);
    CHECK(registry.invoke(sms_poll_reply_native_hash, ctx) == VISE_OK);
    CHECK(ctx.return_i32(0) == 1);
    CHECK(ctx.return_u64(1) == 1u);
    CHECK(phone_comms_unread(native, contact) == 1u);
    PhoneSmsInfo message{};
    CHECK(phone_comms_message_at(native, contact, 1u, message));
    CHECK(std::strcmp(message.body, "No") == 0);
    CHECK(message.direction == phone_sms_outgoing);

    PhoneCommsHooks hooks{};
    hooks.messenger_poll_open = [](void* user, uint32_t sender) {
        return sender == 5u && *static_cast<bool*>(user);
    };
    bool opened = false;
    hooks.user = &opened;
    phone_comms_set_hooks(native, hooks);
    for (const bool ready : {false, true}) {
        opened = ready;
        ctx.reset();
        ctx.push_u64(contact);
        ctx.push_i32(-2);
        CHECK(registry.invoke(sms_poll_reply_native_hash, ctx) == VISE_OK);
        CHECK(ctx.return_i32(0) == (ready ? 1 : 0) && ctx.return_u64(1) == 1u);
        CHECK(phone_comms_unread(native, contact) == (ready ? 0u : 1u));
    }

    ctx.reset();
    ctx.push_u64(contact);
    ctx.push_u64(0x100000000ull);
    CHECK(registry.invoke(sms_poll_reply_native_hash, ctx) == VISE_ERR_INVALID_ARG);
    CHECK(ctx.return_i32(0) == -1);
    return 0;
}

int test_sms_direct_open()
{
    PhoneCommsNative native;
    struct Open {
        PhoneCommsNative* owner;
        uint32_t pending;
        bool sent;
    } open{&native, 22u, false};
    PhoneCommsHooks hooks{};
    hooks.user = &open;
    hooks.messenger_poll_open = [](void* user, uint32_t contact) {
        auto& state = *static_cast<Open*>(user);
        if (contact != state.pending)
            return false;
        state.pending = 0;
        // A new message arriving during the UI callback must stay unread.
        uint32_t id = 0;
        state.sent = phone_sms_send(*state.owner, contact, "Later", 0, 0, id) == VISE_OK;
        return true;
    };
    phone_comms_set_hooks(native, hooks);
    uint32_t id = 0;
    CHECK(phone_sms_send(native, 11, "Older", 0, 0, id) == VISE_OK);
    CHECK(phone_sms_send(native, 22, "First", 0, 0, id) == VISE_OK);
    CHECK(phone_sms_send(native, 22, "Second", 0, 0, id) == VISE_OK);
    int32_t result = -1;
    uint32_t unread = 0;
    CHECK(phone_sms_poll_reply(native, 11, -2, result, unread) == VISE_OK);
    CHECK(!result && unread == 1 && open.pending == 22);
    CHECK(phone_sms_poll_reply(native, 22, -2, result, unread) == VISE_OK);
    CHECK(result == 1 && unread == 2 && open.sent);
    CHECK(phone_sms_poll_reply(native, 22, -2, result, unread) == VISE_OK);
    CHECK(!result && unread == 1);
    CHECK(phone_comms_unread(native, 11) == 1 && phone_comms_unread(native, 22) == 1);
    CHECK(phone_sms_poll_reply(native, 22, -3, result, unread) == VISE_OK);
    CHECK(result == -1 && phone_comms_unread(native, 22) == 1);
    return 0;
}

int test_stock_mirror()
{
    Mock mock;
    PhoneCommsNative native;
    PhoneCommsHooks both = hooks_of(mock);
    both.add_stock_message = &add_stock;
    both.undo_stock_message = &undo_stock;
    phone_comms_set_hooks(native, both);

    uint32_t id = 0u;
    CHECK(phone_sms_send(native, 1u, "Saved", 0, 0x111u, id) == VISE_OK);
    CHECK(phone_sms_send(native, 2u, "Other", 0, 0x222u, id) == VISE_OK);
    CHECK(mock.add_calls == 2);
    CHECK(has_slot(mock, 0x111u));
    CHECK(has_slot(mock, 0x222u));
    CHECK(phone_comms_staged_saves(native) == 2u);
    CHECK(has_label(mock, 0x111u));

    uint32_t notice = 0u;
    CHECK(phone_notify(native, 9u, "N", "T", "Body", phone_notify_label, notice) == VISE_OK);
    CHECK(mock.add_calls == 2);
    CHECK(has_label(mock, 9u));

    bool ok = true;
    mock.undo_fail = true;
    CHECK(phone_sms_clear(native, 1u, ok) == VISE_OK);
    CHECK(!ok);
    CHECK(phone_comms_message_count(native, 1u) == 1u);
    CHECK(phone_comms_staged_saves(native) == 2u);
    CHECK(has_slot(mock, 0x111u));

    mock.undo_fail = false;
    CHECK(phone_sms_clear(native, 1u, ok) == VISE_OK);
    CHECK(ok);
    CHECK(!has_slot(mock, 0x111u));
    CHECK(has_slot(mock, 0x222u));
    CHECK(phone_comms_staged_saves(native) == 1u);
    CHECK(!has_label(mock, 0x111u));
    CHECK(has_label(mock, 9u));
    CHECK(phone_comms_thread_count(native) == 1u);

    CHECK(phone_sms_clear(native, 0u, ok) == VISE_OK);
    CHECK(ok);
    CHECK(mock.slot_count == 0u);
    CHECK(phone_comms_staged_saves(native) == 0u);
    CHECK(phone_comms_thread_count(native) == 0u);
    CHECK(has_label(mock, 9u));

    Mock add_only;
    PhoneCommsNative bare;
    PhoneCommsHooks one = hooks_of(add_only);
    one.add_stock_message = &add_stock;
    phone_comms_set_hooks(bare, one);
    CHECK(phone_sms_send(bare, 3u, "No undo", 0, 0x333u, id) == VISE_OK);
    CHECK(add_only.add_calls == 0);
    CHECK(add_only.slot_count == 0u);
    CHECK(phone_comms_staged_saves(bare) == 0u);

    Mock stuck_mock;
    PhoneCommsNative stuck;
    PhoneCommsHooks paired = hooks_of(stuck_mock);
    paired.add_stock_message = &add_stock;
    paired.undo_stock_message = &undo_stock;
    paired.clear_label = nullptr;
    phone_comms_set_hooks(stuck, paired);
    CHECK(phone_sms_send(stuck, 4u, "Keep", 0, 0x444u, id) == VISE_OK);
    phone_comms_set_hooks(stuck, hooks_of(stuck_mock));
    ok = true;
    CHECK(phone_sms_clear(stuck, 4u, ok) == VISE_OK);
    CHECK(!ok);
    CHECK(phone_comms_message_count(stuck, 4u) == 1u);
    CHECK(has_slot(stuck_mock, 0x444u));

    Mock soft_mock;
    PhoneCommsNative soft;
    PhoneCommsHooks soft_hooks = hooks_of(soft_mock);
    soft_hooks.clear_label = &clear_label_false;
    soft_hooks.add_stock_message = &add_stock;
    soft_hooks.undo_stock_message = &undo_stock;
    phone_comms_set_hooks(soft, soft_hooks);
    CHECK(phone_sms_send(soft, 5u, "Soft", 0, 0x555u, id) == VISE_OK);
    CHECK(phone_sms_clear(soft, 5u, ok) == VISE_OK);
    CHECK(ok);
    CHECK(soft_mock.label_clears == 1);
    CHECK(!has_slot(soft_mock, 0x555u));
    CHECK(phone_comms_thread_count(soft) == 0u);

    bool empty = false;
    CHECK(phone_sms_clear(native, 0u, empty) == VISE_OK);
    CHECK(empty);
    bool unknown = true;
    CHECK(phone_sms_clear(native, 0x777u, unknown) == VISE_OK);
    CHECK(!unknown);
    return 0;
}

int test_message_cap()
{
    Mock mock;
    PhoneCommsNative native;
    phone_comms_set_hooks(native, hooks_of(mock));
    int32_t count = -1;
    CHECK(phone_sms_set_replies(native, 1u, "Yes", count) == VISE_OK);
    uint32_t id = 0u;
    for (uint32_t i = 0u; i < phone_comms_max_messages; ++i)
        CHECK(phone_sms_send(native, 1u, "M", 0, 0u, id) == VISE_OK);
    CHECK(phone_sms_send(native, 1u, "M", 0, 0u, id) == VISE_ERR_OUT_OF_MEMORY);
    CHECK(phone_comms_message_count(native, 1u) == phone_comms_max_messages);
    CHECK(!phone_comms_select_reply(native, 1u, 0u));
    CHECK(phone_comms_message_count(native, 1u) == phone_comms_max_messages);

    for (uint32_t contact = 2u; contact <= phone_comms_max_threads; ++contact)
        CHECK(phone_sms_send(native, contact, "T", 1, 0u, id) == VISE_OK);
    CHECK(phone_comms_thread_count(native) == phone_comms_max_threads);
    CHECK(phone_sms_send(native, 1000u, "T", 1, 0u, id) == VISE_ERR_OUT_OF_MEMORY);
    CHECK(phone_comms_thread_count(native) == phone_comms_max_threads);
    CHECK(phone_comms_message_count(native, 1u) == phone_comms_max_messages);
    return 0;
}

int test_calls()
{
    Mock mock;
    PhoneCommsNative native;
    phone_comms_set_hooks(native, hooks_of(mock));
    PhoneCallInfo info{};
    CHECK(phone_comms_call_info(native, info));
    CHECK(info.phase == phone_call_idle);

    uint32_t id = 0u;
    CHECK(phone_incoming_call(native, 0u, "", "Incoming", 0u, id) == VISE_ERR_INVALID_ARG);
    CHECK(phone_incoming_call(native, 0u, nullptr, "Incoming", 0u, id) == VISE_ERR_INVALID_ARG);
    CHECK(phone_incoming_call(native, 1u, "Lucia", "Now", 1u, id) == VISE_ERR_INVALID_ARG);

    CHECK(phone_incoming_call(native, 0u, "Lucia", "", 0u, id) == VISE_OK);
    CHECK(id != 0u);
    CHECK(mock.show_calls == 1);
    CHECK(mock.last_icon == 0u);
    CHECK(std::strcmp(mock.last_caller, "Lucia") == 0);
    CHECK(std::strcmp(mock.last_status, "Incoming") == 0);
    CHECK(phone_comms_call_info(native, info));
    CHECK(info.phase == phone_call_ringing);
    CHECK(info.id == id);
    CHECK(info.contact == joaat("Lucia"));
    CHECK(info.screen_id == mock.screen_id);
    CHECK(std::strcmp(info.status, "Incoming") == 0);

    uint32_t busy = 5u;
    CHECK(phone_incoming_call(native, 1u, "Other", "Incoming", 0u, busy) == VISE_OK);
    CHECK(busy == 0u);
    CHECK(mock.show_calls == 1);
    CHECK(phone_comms_call_info(native, info));
    CHECK(info.phase == phone_call_ringing);
    CHECK(info.id == id);

    bool ended = true;
    CHECK(phone_end_call(native, phone_end_hangup, ended) == VISE_OK);
    CHECK(!ended);
    CHECK(phone_comms_call_info(native, info));
    CHECK(info.phase == phone_call_ringing);
    CHECK(mock.end_calls == 0);

    uint32_t phase = 0u;
    uint32_t call_id = 0u;
    uint32_t contact = 0u;
    CHECK(phone_call_state(native, phone_call_poll, phase, call_id, contact) == VISE_OK);
    CHECK(phase == phone_call_ringing);
    CHECK(call_id == id);
    CHECK(phone_call_state(native, phone_call_answer, phase, call_id, contact) == VISE_OK);
    CHECK(phase == phone_call_active);
    CHECK(mock.update_calls == 1);
    CHECK(mock.last_state == static_cast<int32_t>(phone_call_active));
    CHECK(mock.last_screen == mock.screen_id);
    CHECK(std::strcmp(mock.last_status, "Connected") == 0);
    // Repeated answer polls must not restart the native handset transition.
    CHECK(phone_call_state(native, phone_call_answer, phase, call_id, contact) == VISE_OK);
    CHECK(phase == phone_call_active && call_id == id && mock.update_calls == 1);
    CHECK(phone_end_call(native, phone_end_decline, ended) == VISE_OK);
    CHECK(!ended);
    CHECK(phone_comms_call_info(native, info));
    CHECK(info.phase == phone_call_active);

    CHECK(phone_end_call(native, phone_end_hangup, ended) == VISE_OK);
    CHECK(ended);
    CHECK(mock.end_calls == 1);
    CHECK(mock.last_screen == mock.screen_id);
    CHECK(phone_comms_call_info(native, info));
    CHECK(info.phase == phone_call_ended);
    CHECK(phone_end_call(native, phone_end_hangup, ended) == VISE_OK);
    CHECK(!ended);
    CHECK(phone_comms_call_info(native, info));
    CHECK(info.phase == phone_call_ended);
    CHECK(phone_end_call(native, phone_end_dismiss, ended) == VISE_OK);
    CHECK(ended);
    CHECK(phone_comms_call_info(native, info));
    CHECK(info.phase == phone_call_idle);
    CHECK(info.id == 0u);

    CHECK(phone_call_state(native, 2, phase, call_id, contact) == VISE_ERR_INVALID_ARG);
    CHECK(phone_end_call(native, 9u, ended) == VISE_ERR_INVALID_ARG);
    return 0;
}

int test_call_decline_and_offline()
{
    Mock mock;
    PhoneCommsNative native;
    phone_comms_set_hooks(native, hooks_of(mock));
    uint32_t id = 0u;
    CHECK(phone_incoming_call(native, 8u, "Sam", "Ring", 0u, id) == VISE_OK);
    bool ok = false;
    CHECK(phone_end_call(native, phone_end_dismiss, ok) == VISE_OK);
    CHECK(ok);
    PhoneCallInfo info{};
    CHECK(phone_comms_call_info(native, info));
    CHECK(info.phase == phone_call_ended);
    CHECK(mock.end_calls == 1);
    uint32_t phase = 9u;
    uint32_t call_id = 9u;
    uint32_t contact = 9u;
    CHECK(phone_call_state(native, phone_call_answer, phase, call_id, contact) == VISE_OK);
    CHECK(phase == phone_call_ended);
    CHECK(phone_end_call(native, phone_end_hangup, ok) == VISE_OK);
    CHECK(!ok);

    PhoneCommsNative quiet;
    uint32_t quiet_id = 0u;
    CHECK(phone_incoming_call(quiet, 3u, "Ada", nullptr, 0u, quiet_id) == VISE_OK);
    CHECK(phone_comms_call_info(quiet, info));
    CHECK(info.phase == phone_call_ringing);
    CHECK(info.screen_id == 0u);
    CHECK(std::strcmp(info.status, "Incoming") == 0);
    CHECK(phone_call_state(quiet, phone_call_answer, phase, call_id, contact) == VISE_OK);
    CHECK(phase == phone_call_active);
    CHECK(phone_end_call(quiet, phone_end_hangup, ok) == VISE_OK);
    CHECK(ok);
    CHECK(phone_comms_call_info(quiet, info));
    CHECK(info.phase == phone_call_ended);
    return 0;
}

int test_fault()
{
    Mock mock;
    g_fault_mock = &mock;
    PhoneCommsNative native;
    PhoneCommsHooks hooks{};
    hooks.user = &mock;
    hooks.post_hint = &hint_fault;
    hooks.on_fault = &note_fault;
    phone_comms_set_hooks(native, hooks);
    uint32_t first = 0u;
    CHECK(phone_notify(native, 1u, "A", "T", "Body", 0u, first) == VISE_OK);
    CHECK(first != 0u);
    CHECK(mock.hint_calls == 1);
    CHECK(mock.faults == 1);
    CHECK(mock.saw_fault);
    CHECK(mock.fault_step != nullptr);
    CHECK(std::strcmp(mock.fault_step, "post_hint") == 0);
    uint32_t second = 0u;
    CHECK(phone_notify(native, 1u, "A", "T", "Again", 0u, second) == VISE_OK);
    CHECK(second != 0u);
    CHECK(mock.hint_calls == 1);
    CHECK(phone_comms_notification_count(native) == 2u);
    g_fault_mock = nullptr;
    return 0;
}

int test_shutdown()
{
    Mock mock;
    PhoneCommsNative native;
    PhoneCommsHooks hooks = hooks_of(mock);
    hooks.add_stock_message = &add_stock;
    hooks.undo_stock_message = &undo_stock;
    phone_comms_set_hooks(native, hooks);
    uint32_t id = 0u;
    CHECK(phone_sms_send(native, 1u, "Keep", 0, 0x61u, id) == VISE_OK);
    CHECK(phone_notify(native, 1u, "A", "T", "N", phone_notify_label, id) == VISE_OK);
    CHECK(phone_incoming_call(native, 1u, "Ada", "Ring", 0u, id) == VISE_OK);
    CHECK(has_label(mock, 0x61u));
    CHECK(has_label(mock, 1u));
    phone_comms_shutdown(native);
    CHECK(mock.end_calls == 1);
    CHECK(mock.last_screen == mock.screen_id);
    CHECK(mock.slot_count == 0u);
    CHECK(phone_comms_staged_saves(native) == 0u);
    CHECK(mock.label_count == 0u);
    CHECK(phone_comms_notification_count(native) == 0u);
    CHECK(phone_comms_thread_count(native) == 0u);
    CHECK(phone_sms_send(native, 1u, "Later", 0, 0u, id) == VISE_ERR_UNAVAILABLE);
    PhoneCallInfo info{};
    CHECK(phone_comms_call_info(native, info));
    CHECK(info.phase == phone_call_idle);
    return 0;
}

int test_register_and_utf8()
{
    Mock mock;
    PhoneCommsNative native;
    NativeRegistry registry;
    CHECK(register_phone_comms(registry, native) == VISE_OK);
    CHECK(registry.count() == 8u);
    const char* names[] = {
        phone_notify_native_name,      sms_send_native_name,          sms_set_replies_native_name,
        sms_poll_reply_native_name,    sms_clear_thread_native_name,  phone_incoming_call_native_name,
        phone_call_state_native_name,  phone_end_call_native_name,
    };
    const uint64_t hashes[] = {
        phone_notify_native_hash,      sms_send_native_hash,          sms_set_replies_native_hash,
        sms_poll_reply_native_hash,    sms_clear_thread_native_hash,  phone_incoming_call_native_hash,
        phone_call_state_native_hash,  phone_end_call_native_hash,
    };
    for (uint32_t i = 0u; i < 8u; ++i) {
        const auto found = registry.find_hash_by_name(names[i]);
        CHECK(found.has_value());
        CHECK(*found == hashes[i]);
    }
    CHECK(register_phone_comms(registry, native) == VISE_ERR_ALREADY_REGISTERED);
    CHECK(registry.count() == 8u);
    CHECK(registry.contains(phone_notify_native_hash));

    phone_comms_set_hooks(native, hooks_of(mock));
    NativeCallContext ctx;
    ctx.push_u64(0u);
    ctx.push_ptr("Lucia");
    ctx.push_ptr("Hi");
    ctx.push_ptr("Body");
    ctx.push_u64(phone_notify_sms);
    CHECK(registry.invoke(phone_notify_native_hash, ctx) == VISE_OK);
    CHECK(ctx.return_u64() != 0u);
    CHECK(!mock.hint_picture && mock.hint_duration == 4000);
    CHECK(mock.hint_contact == joaat("Lucia"));
    for (uint32_t i = 0; i <= phone_comms_max_notifications; ++i) {
        ctx.reset();
        ctx.push_u64(1);
        ctx.push_ptr("Lucia");
        ctx.push_ptr("Hi");
        ctx.push_ptr("Body");
        ctx.push_u64(phone_notify_sms);
        ctx.push_u64(0x123456789ABCDEF0ull);
        ctx.push_u64(2500);
        CHECK(registry.invoke(phone_notify_native_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64() == 10 && mock.hint_picture == 0x123456789ABCDEF0ull);
        CHECK(mock.hint_duration == 2500);
        CHECK(mock.hint_contact == 1 && mock.last_style == phone_notify_sms);
    }

    ctx.reset();
    ctx.push_u64(0x100000000ull);
    ctx.push_ptr("Lucia");
    ctx.push_ptr("Hi");
    ctx.push_ptr("Body");
    ctx.push_u64(0u);
    CHECK(registry.invoke(phone_notify_native_hash, ctx) == VISE_ERR_INVALID_ARG);
    CHECK(ctx.return_u64() == 0u);

    uint32_t id = 0u;
    CHECK(phone_notify(native, 1u, "A", "T", "Bad\x01", 0u, id) == VISE_ERR_INVALID_ARG);
    const char overlong[] = {'\xC0', '\x80', '\0'};
    CHECK(phone_notify(native, 1u, "A", "T", overlong, 0u, id) == VISE_ERR_INVALID_ARG);
    char big[257] = {};
    std::memset(big, 'm', 256u);
    CHECK(phone_notify(native, 1u, "A", "T", big, phone_notify_silent, id) == VISE_ERR_INVALID_ARG);
    char fit[256] = {};
    std::memset(fit, 'm', 255u);
    CHECK(phone_notify(native, 1u, "A", "T", fit, phone_notify_silent, id) == VISE_OK);
    CHECK(id != 0u);
    return 0;
}

} // namespace

int main()
{
    if (const int rc = test_notify())
        return rc;
    if (const int rc = test_notify_cap())
        return rc;
    if (const int rc = test_sms_thread())
        return rc;
    if (const int rc = test_sms_native_select())
        return rc;
    if (const int rc = test_sms_direct_open())
        return rc;
    if (const int rc = test_stock_mirror())
        return rc;
    if (const int rc = test_message_cap())
        return rc;
    if (const int rc = test_calls())
        return rc;
    if (const int rc = test_call_decline_and_offline())
        return rc;
    if (const int rc = test_fault())
        return rc;
    if (const int rc = test_shutdown())
        return rc;
    if (const int rc = test_register_and_utf8())
        return rc;
    std::printf("phone_comms_tests: ok\n");
    return 0;
}
