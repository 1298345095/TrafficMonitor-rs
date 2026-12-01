use super::{
    Button, DialogWindow, Duration, StackPanel, TextBlock, TextWrapping, View, ViewContext, forms,
    info, tr,
};
use std::time::Instant;
use traffic_monitor_rs::network_details::{
    DetailsRequest, DetailsWorker, NetworkDetails, PUBLIC_IPV4_SOURCE, PUBLIC_IPV6_SOURCE,
    PublicIpLookup,
};
#[derive(Clone, Copy)]
pub enum Message {
    Public,
}
pub struct Network {
    model: NetworkDetails,
    worker: Option<DetailsWorker>,
    started: Instant,
    requested: Option<Instant>,
    replied: Option<Instant>,
    public: Option<(DetailsRequest, PublicIpLookup)>,
    public_context: Option<DetailsRequest>,
    public_text: String,
    error: String,
}
impl Network {
    pub fn new() -> Self {
        Self {
            model: NetworkDetails::default(),
            worker: None,
            started: Instant::now(),
            requested: None,
            replied: None,
            public: None,
            public_context: None,
            public_text: tr("ui.public_ip_ipv4_ipv6_click_the_button_to_query_on_demand").into(),
            error: String::new(),
        }
    }
    pub fn update(&mut self, message: Message) {
        match message {
            Message::Public => {
                if self.public.is_none() {
                    let request = self.model.request();
                    self.public_context = Some(request.clone());
                    match PublicIpLookup::start() {
                        Ok(lookup) => {
                            self.public = Some((request, lookup));
                            self.public_text =
                                tr("ui.looking_up_public_ipv4_ipv6_other_windows_remain_available")
                                    .into();
                        }
                        Err(error) => self.public_text = error.to_string(),
                    }
                }
            }
        }
    }
    pub fn poll(&mut self, snapshot: &super::super::Snapshot) {
        if let Some(base) = snapshot.base.as_ref() {
            self.model.observe(base, self.started.elapsed());
            if self.worker.is_none() {
                match DetailsWorker::start() {
                    Ok(worker) => self.worker = Some(worker),
                    Err(error) => self.error = error.to_string(),
                }
            }
        }
        if let Some(worker) = self.worker.as_ref() {
            while let Some((request, result)) = worker.poll() {
                let error = result.as_ref().err().map(ToString::to_string);
                if self.model.complete(&request, result) {
                    self.replied = Some(Instant::now());
                    self.error = error.unwrap_or_default();
                }
            }
            if self
                .requested
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(1))
            {
                worker.request(self.model.request());
                self.requested = Some(Instant::now());
            }
        }
        if self
            .replied
            .is_some_and(|at| at.elapsed() > Duration::from_secs(5))
        {
            self.model.complete(
                &self.model.request(),
                Err(traffic_monitor_rs::monitor::SamplingError::from(tr(
                    "ui.network_details_were_interrupted_waiting_to_recover",
                ))),
            );
        }
        if self
            .public_context
            .as_ref()
            .is_some_and(|request| *request != self.model.request())
        {
            self.public = None;
            self.public_context = None;
            self.public_text = tr(
                "ui.the_network_selection_or_interface_state_changed_look_up_the_public_ip_again",
            )
            .into();
        }
        if let Some(result) = self
            .public
            .as_ref()
            .and_then(|(request, lookup)| lookup.poll().map(|result| (request.clone(), result)))
        {
            self.public = None;
            if result.0 == self.model.request() {
                let values = result
                    .1
                    .map(|value| value.map_or_else(|error| error, |value| value.display_text()));
                self.public_text = traffic_monitor_rs::localization::format(
                    "ui.public_ip_ipv4_public_ip_ipv6",
                    &[&values[0], &values[1]],
                );
            }
        }
    }
    pub fn view(
        &self,
        snapshot: &super::super::Snapshot,
        context: &ViewContext<DialogWindow>,
    ) -> View {
        StackPanel::new()
            .spacing(20.0)
            .children((
                info(&self.error, true),
                super::super::card(
                    TextBlock::new()
                        .text(self.model.display_text())
                        .line_height(24.0)
                        .text_wrapping(TextWrapping::Wrap)
                        .is_text_selection_enabled(true),
                ),
                forms::section(
                    "ui.public_address",
                    vec![
                        Button::new()
                            .content(tr("ui.query_public_ipv4_ipv6"))
                            .is_enabled(self.public.is_none() && snapshot.root.is_some())
                            .on_click(context.message(super::Message::Network(Message::Public)))
                            .into(),
                        TextBlock::new()
                            .text(&self.public_text)
                            .text_wrapping(TextWrapping::Wrap)
                            .is_text_selection_enabled(true)
                            .into(),
                        super::super::caption(tr(
                            "ui.uses_system_routing_the_result_does_not_identify_a_bound_egress_for_the_selected_interfa",
                        ))
                        .into(),
                        TextBlock::new()
                            .text(format!("{PUBLIC_IPV4_SOURCE}\n{PUBLIC_IPV6_SOURCE}"))
                            .opacity(0.65)
                            .text_wrapping(TextWrapping::Wrap)
                            .into(),
                    ],
                ),
            ))
            .into()
    }
}
