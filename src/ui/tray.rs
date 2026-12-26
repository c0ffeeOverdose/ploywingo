use gtk::{
    gio,
    glib::{
        Variant,
        variant::{ObjectPath, ToVariant},
    },
};
use std::{collections::HashMap, rc::Rc};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ITEM: &str = "/StatusNotifierItem";
const MENU: &str = "/StatusNotifierItem/Menu";

const INTERFACES: &str = r#"
<node>
  <interface name="org.kde.StatusNotifierItem">
    <property name="Category" type="s" access="read"/>
    <property name="Id" type="s" access="read"/>
    <property name="Title" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="IconName" type="s" access="read"/>
    <property name="ItemIsMenu" type="b" access="read"/>
    <property name="Menu" type="o" access="read"/>
    <method name="Activate"><arg type="i"/><arg type="i"/></method>
    <method name="SecondaryActivate"><arg type="i"/><arg type="i"/></method>
    <method name="ContextMenu"><arg type="i"/><arg type="i"/></method>
    <method name="Scroll"><arg type="i"/><arg type="s"/></method>
  </interface>
  <interface name="com.canonical.dbusmenu">
    <property name="Version" type="u" access="read"/>
    <property name="TextDirection" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="IconThemePath" type="as" access="read"/>
    <method name="GetLayout">
      <arg type="i"/><arg type="i"/><arg type="as"/>
      <arg type="u" direction="out"/><arg type="(ia{sv}av)" direction="out"/>
    </method>
    <method name="GetGroupProperties">
      <arg type="ai"/><arg type="as"/><arg type="a(ia{sv})" direction="out"/>
    </method>
    <method name="GetProperty">
      <arg type="i"/><arg type="s"/><arg type="v" direction="out"/>
    </method>
    <method name="Event"><arg type="i"/><arg type="s"/><arg type="v"/><arg type="u"/></method>
    <method name="EventGroup"><arg type="a(isvu)"/><arg type="ai" direction="out"/></method>
    <method name="AboutToShow"><arg type="i"/><arg type="b" direction="out"/></method>
    <method name="AboutToShowGroup">
      <arg type="ai"/><arg type="ai" direction="out"/><arg type="ai" direction="out"/>
    </method>
  </interface>
</node>"#;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Action {
    Show,
    Launcher,
    Quit,
}

const ENTRIES: [(i32, &str, Action); 3] = [
    (1, "Show LINE", Action::Show),
    (2, "Open Ploywingo", Action::Launcher),
    (3, "Quit…", Action::Quit),
];

pub(super) struct Tray {
    connection: gio::DBusConnection,
    objects: Vec<gio::RegistrationId>,
    watcher: Option<gio::WatcherId>,
}

impl Drop for Tray {
    fn drop(&mut self) {
        if let Some(id) = self.watcher.take() {
            gio::bus_unwatch_name(id);
        }
        for id in self.objects.drain(..) {
            let _ = self.connection.unregister_object(id);
        }
        self.connection.close(gio::Cancellable::NONE, |_| {});
    }
}

impl Tray {
    pub(super) fn new(on_action: impl Fn(Action) + 'static) -> Option<Self> {
        // Watchers remove the item when its bus connection disappears.
        let address =
            gio::dbus_address_get_for_bus_sync(gio::BusType::Session, gio::Cancellable::NONE)
                .ok()?;
        let connection = gio::DBusConnection::for_address_sync(
            &address,
            gio::DBusConnectionFlags::AUTHENTICATION_CLIENT
                | gio::DBusConnectionFlags::MESSAGE_BUS_CONNECTION,
            None,
            gio::Cancellable::NONE,
        )
        .ok()?;
        let node = gio::DBusNodeInfo::for_xml(INTERFACES).ok()?;
        let item = node.lookup_interface("org.kde.StatusNotifierItem")?;
        let menu = node.lookup_interface("com.canonical.dbusmenu")?;
        let menu_path = ObjectPath::try_from(MENU).ok()?;
        let mut tray = Self {
            connection: connection.clone(),
            objects: Vec::new(),
            watcher: None,
        };
        let on_action = Rc::new(on_action);
        let activate = on_action.clone();
        let item_id = connection
            .register_object(ITEM, &item)
            .property(move |_, _, _, _, name| match name {
                "Category" => "Communications".to_variant(),
                "Id" | "IconName" => crate::APP_ID.to_variant(),
                "Title" => super::NAME.to_variant(),
                "Status" => "Active".to_variant(),
                "ItemIsMenu" => false.to_variant(),
                "Menu" => menu_path.to_variant(),
                _ => unreachable!(),
            })
            .method_call(move |_, _, _, _, method, _, invocation| {
                invocation.return_value(None);
                if matches!(method, "Activate" | "SecondaryActivate") {
                    activate(Action::Show);
                }
            })
            .build()
            .ok()?;
        tray.objects.push(item_id);
        let menu_id = connection
            .register_object(MENU, &menu)
            .property(|_, _, _, _, name| match name {
                "Version" => 3u32.to_variant(),
                "TextDirection" => "ltr".to_variant(),
                "Status" => "normal".to_variant(),
                "IconThemePath" => Vec::<String>::new().to_variant(),
                _ => unreachable!(),
            })
            .method_call(move |_, _, _, _, method, args, invocation| {
                if let Some(reply) = menu_call(method, args, &*on_action) {
                    invocation.return_value(Some(&reply));
                } else {
                    invocation.return_dbus_error(
                        "org.freedesktop.DBus.Error.InvalidArgs",
                        "Unknown menu item or property",
                    );
                }
            })
            .build()
            .ok()?;
        tray.objects.push(menu_id);
        tray.watcher = Some(gio::bus_watch_name_on_connection(
            &connection,
            WATCHER,
            gio::BusNameWatcherFlags::NONE,
            |bus, name, _| {
                bus.call(
                    Some(name),
                    "/StatusNotifierWatcher",
                    WATCHER,
                    "RegisterStatusNotifierItem",
                    Some(&(ITEM,).to_variant()),
                    None,
                    gio::DBusCallFlags::NONE,
                    -1,
                    gio::Cancellable::NONE,
                    |result| {
                        if let Err(error) = result {
                            eprintln!("Cannot register tray icon: {error}");
                        }
                    },
                );
            },
            |_, _| {},
        ));
        Some(tray)
    }
}

fn properties(id: i32, names: &[String]) -> Option<HashMap<&'static str, Variant>> {
    let (key, value) = if id == 0 {
        ("children-display", "submenu")
    } else {
        let (_, label, _) = ENTRIES.iter().find(|entry| entry.0 == id)?;
        ("label", *label)
    };
    let mut props = HashMap::new();
    if names.is_empty() || names.iter().any(|name| name == key) {
        props.insert(key, value.to_variant());
    }
    Some(props)
}

fn menu_call(method: &str, args: Variant, on_action: &dyn Fn(Action)) -> Option<Variant> {
    let event = |event: &Variant| {
        let id = event.child_get::<i32>(0);
        if let Some((_, _, action)) = ENTRIES.iter().find(|entry| entry.0 == id) {
            if event.child_get::<String>(1) == "clicked" {
                on_action(*action);
            }
        } else if id != 0 {
            return Some(id);
        }
        None
    };
    Some(match method {
        "GetLayout" => {
            let (id, depth, names) = args.get::<(i32, i32, Vec<String>)>()?;
            let mut children = Vec::new();
            if id == 0 && depth != 0 {
                for (child, _, _) in ENTRIES {
                    children.push(
                        (child, properties(child, &names)?, Vec::<Variant>::new()).to_variant(),
                    );
                }
            }
            (1u32, (id, properties(id, &names)?, children)).to_variant()
        }
        "GetGroupProperties" => {
            let (mut ids, names) = args.get::<(Vec<i32>, Vec<String>)>()?;
            if ids.is_empty() {
                ids.push(0);
                ids.extend(ENTRIES.map(|entry| entry.0));
            }
            let rows = ids
                .into_iter()
                .filter_map(|id| Some((id, properties(id, &names)?)))
                .collect::<Vec<_>>();
            (rows,).to_variant()
        }
        "GetProperty" => {
            let (id, name) = args.get::<(i32, String)>()?;
            (properties(id, &[])?.remove(name.as_str())?,).to_variant()
        }
        "Event" => {
            if event(&args).is_some() {
                return None;
            }
            ().to_variant()
        }
        "EventGroup" => {
            let errors = args
                .child_value(0)
                .iter()
                .filter_map(|item| event(&item))
                .collect::<Vec<_>>();
            (errors,).to_variant()
        }
        "AboutToShow" => (false,).to_variant(),
        "AboutToShowGroup" => (Vec::<i32>::new(), Vec::<i32>::new()).to_variant(),
        _ => return None,
    })
}

#[cfg(test)]
pub(super) fn check_actions() {
    use gtk::glib;
    use std::cell::RefCell;
    let actions = Rc::new(RefCell::new(Vec::new()));
    let received = actions.clone();
    let tray = Tray::new(move |action| received.borrow_mut().push(action)).unwrap();
    let client = &tray.connection;
    let dest = tray.connection.unique_name().unwrap();
    let call = |path: &str, interface: &str, method: &str, args: Variant| {
        glib::MainContext::default()
            .block_on(client.call_future(
                Some(&dest),
                path,
                interface,
                method,
                Some(&args),
                None,
                gio::DBusCallFlags::NONE,
                2000,
            ))
            .unwrap()
    };
    call(
        ITEM,
        "org.kde.StatusNotifierItem",
        "Activate",
        (0, 0).to_variant(),
    );
    let menu = "com.canonical.dbusmenu";
    let reply = call(
        MENU,
        menu,
        "GetLayout",
        (0, -1, Vec::<String>::new()).to_variant(),
    );
    let children = reply.child_value(1).child_value(2);
    assert_eq!(children.n_children(), 3);
    for child in children.iter() {
        let id = child.as_variant().unwrap().child_get::<i32>(0);
        call(
            MENU,
            menu,
            "Event",
            (id, "clicked", 0.to_variant(), 0u32).to_variant(),
        );
    }
    assert_eq!(
        *actions.borrow(),
        [Action::Show, Action::Show, Action::Launcher, Action::Quit]
    );
}
