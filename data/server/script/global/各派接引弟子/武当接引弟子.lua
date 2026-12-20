-- 武当接引弟子 模板 武当道人
-- By: Dan_Deng(2003-10-28) 由人物对话修改而来
-- Update: Dan_Deng(2004-05-25) 体服技能全开修改（调用外部文件方式）
Include("\\script\\task\\newtask\\newtask_head.lua")
Include("\\script\\task\\newtask\\education\\knowmagic.lua")
Include("\\script\\global\\skills_table.lua")
Include("\\script\\global\\map_helper.lua")
Include( "\\script\\missions\\freshman_match\\head.lua" )
npc_name = "Võ Đang Đạo Nhân"

function default_talk()
	check_WDtask()
	player_Faction = GetFaction()
	Uworld1000 = nt_getTask(1000)
	if (( Uworld1000 == 240 ) or ( Uworld1000 == 250 )) and ( GetLastFactionNumber() == 8 ) then
			nt_setTask(1000,250)
			Talk(1,"Uworld1000_jiaoyuwudang","Ngươi đã là đệ tử của bổn phái, không cần đi nữa, có thể trực tiếp gặp Long Ngũ nói chuyện.")
	elseif (player_Faction == "emei") then
		Talk(1,"","Nga My nữ hiệp! Tiểu đạo xin kính lễ! Sư phụ Thanh Hiểu Sư Thái có khỏe không?")
	elseif (player_Faction == "cuiyan") then
		Talk(1,"","Tiểu đạo rất bội phục công phu Thúy Yên môn! Không biết cô nương có gì chỉ giáo!?")
	elseif (player_Faction == "tangmen") then
		Talk(1,"","Tuy chưởng môn quý phái tính tình nóng nảy, hành sự không theo qui tắc, nhưng rất thẳng thắn! Không hổ danh chân quân tử!")
	elseif (player_Faction == "wudu") then
		Talk(1,"","Bản lĩnh dùng độc cao siêu thì cuối cùng cũng là hạ đẳng đê hèn! Không có tinh thần võ học!")
	elseif (player_Faction == "tianwang") then
		Talk(1,"","Sớm nghe nói huynh đệ Thiên vương bang ai cũng là anh hùng hảo hán! Hôm nay gặp mặt quả nhiên danh bất hư truyền!")
	elseif (player_Faction == "shaolin") then
		Talk(1,"","Thì ra là tiểu sư phụ Thiếu lâm! Không biết có gì chỉ giáo!")
	elseif (player_Faction == "wudang") then
		Say("Ta luôn nhớ về sư phụ! Ông ấy không biết có khỏe không!?",4,"Nhờ sư huynh đưa ta về núi!/return_yes","Tìm hiểu khu vực luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Sư phụ là người đáng kính!/no")
--		Say("武当道人：不好意思，因为有些人的任务状态不正确，我们正在重新为门下弟子进行检查。你要检查你的任务状态吗？如果你认为你的状态是正确的就不必检查了。",2,"检查/wd_check_yes","不用了/wd_check_no")
	elseif (player_Faction == "kunlun") then
		Talk(1,"","Thì ra là đệ tử Côn Lôn phái! Không biết có gì chỉ giáo!")
	elseif (player_Faction == "tianren") then
		Talk(1,"","Kẻ ăn mày này vốn từ lâu ngưỡng mộ Nga My kiếm thuật. Hôm nay được gặp nữ hiệp đây, thật thỏa lòng mong ước!")
	elseif (player_Faction == "gaibang") then
		Talk(1,"","Bang chủ của quý bang và chưởng môn của tệ phái vốn là bằng hữu tri giao! Quý bang có việc gì tệ phái nhất định lập tức giúp đỡ!")
	elseif (nt_getTask(75) == 255) then		-- 学了野球拳的，不允许再入门派
		Talk(1,"","Tự học khổ luyện! Tại hạ vô cùng bội phục!")
	else
		UTask_wd = nt_getTask(5)
		if ((UTask_wd > 5*256) and (UTask_wd < 10*256)) then		-- 入门任务中
			Talk(1,"","Ngươi đã tiếp nhận nhiệm vụ nhập môn nhưng vẫn chưa hoàn thành! Hãy mau tìm về cho Thanh Phong chiếc thùng bị rơi xuống giếng!")
		elseif (UTask_wd >= 70) and (player_Faction ~= "wudang") then					--已经出师
			Say("Tuy ngươi đã xuất sư nhưng chúng ta vẫn thường nhớ đến! Dạo này có khỏe không?",3,"Tìm hiểu sở trường luyện công/map_help","Tìm hiểu võ nghệ bổn môn/skill_help","Kết thúc đối thoại/no")
		else
			Talk(3, "select", "Thiên hạ võ học, Bắc tôn Thiếu lâm, nam sùng Võ Đang. Chắc ngươi đã từng nghe qua?", "Võ công bổn phái lấy tĩnh chế động, lấy nhu khắc cương, lấy ngắn thắng dài, lấy chậm đánh nhanh, lấy ý vận khí, lấy khí vận thân, đánh sau tới trước. Khiêm tốn điềm đạm, lấy vô hình thắng hữu hình, đó là cảnh giới võ học tối cao!", "Võ nghệ bổn môn có 'ngũ bất truyền': yếu đuối, hiểm độc, háo thắng, cuồng tửu, gian dâm sẽ không truyền võ công")
		end
	end
end;

function select()
	UTask_wd = nt_getTask(5)
	UTask_kl = nt_getTask(9)
	if ((UTask_kl > 5*256) and (UTask_kl < 10*256)) then		-- 已接了昆仑入门任务
		Talk(1,"","Thì ra ngươi vốn muốn đến Côn Lôn học phù pháp đạo thuật!")
	elseif (GetSeries() == 4) and (GetCamp() == 0) and (UTask_kl < 5*256) and (UTask_wd < 5*256) then		--火系、未入昆仑武当
		if (GetLevel() >= 10) then						--等级达到十级
			Say("Nếu muốn gia nhập bổn phái phải thay đổi tâm tính, chuyển tâm tu hành, tương lai có rất nhiều cơ hội chờ đón ngươi!", 3, "Gia nhập Võ Đang/go", "Để ta suy nghĩ kỹ lại xem/no","Tìm hiểu tinh hoa võ nghệ các môn phái/Uworld1000_knowmagic")
		else
			Say("Căn bản của ngươi còn kém lắm! Hãy đi luyện tập thêm, bao giờ đến <color=Red>cấp 10<color> lại đến tìm ta", 0)
		end
	end
end;

function go()
	Uworld1000 = nt_getTask(1000)
	if ( Uworld1000 == 240 ) or ( Uworld1000 == 250 ) then
		nt_setTask(1000,260)
	end
	SetRevPos(81,40)	 					--设置重生点
	nt_setTask(5, 10*256)
	SetFaction("wudang")      				--玩家加入武当
	SetCamp(1)
	SetCurCamp(1)
	SetRank(7)
	nt_setTask(137,65)
	SetLastFactionNumber(8)
-- 直接处理流程
--	nt_setTask(5,80*256)
--	SetRank(73)
--	Msg2Player("欢迎你加入武当派，测试中直接学会本门所有技能。")
	add_wd(GetLevel())		-- 调用skills_table.lua中的函数，参数为学到多少级技能。
-- 结束
	Msg2Player("Hoan nghên bạn gia nhập Võ Đang phái! Hãy bắt đầu từ một Đạo đồng! Học được võ công Nộ Lôi Chỉ, Thương hải Minh Nguyệt!")
	AddNote("gia nhập Võ Đang phái, trở thành Đạo đồng!")
	Msg2Faction("wudang",GetName().."từ hôm nay gia nhập Võ Đang phái, trước tiên đến bái kiến các vị sư huynh, sư tỷ!",GetName())
---off--	NewWorld(81, 1574, 3224)				--把玩家传送到门派入口

end;

function return_yes()
	NewWorld(81, 1574, 3224)			--把玩家传送到门派入口
end;

function wd_check_yes()
	if (GetSeries() ~= 4) then
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể đi nhận nhiệm vụ xuất sư.")
	elseif (HaveMagic(164) >= 0) then		-- 做完了50级任务,剥及而复
		nt_setTask(5,60*256)
		Talk(1,"","Ta đã phục hồi lại trạng thái nhiệm vụ của ngươi! Bây giờ ngươi có thể đi nhận nhiệm vụ xuất sư ")
	elseif (HaveMagic(161) >= 0) then		-- 做完了40级任务,两仪心法
		nt_setTask(5,50*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 40.")
	elseif (HaveMagic(158) >= 0) then		-- 做完了30级任务,剑飞惊天
		nt_setTask(5,40*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 30.")
	elseif (HaveMagic(156) >= 0) then		-- 做完了20级任务,纯阳心法
		nt_setTask(5,30*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 20.")
	elseif (HaveMagic(151) >= 0) then		-- 做完了10级任务,武当剑法
		nt_setTask(5,20*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã hoàn thành nhiệm vụ cấp 10.")
	else
		nt_setTask(5,10*256)
		Talk(1,"","Ta đã chỉnh lý lại trạng thái nhiệm vụ của ngươi. Ngươi đã có thể nhận nhiệm vụ cấp 10.")
	end
end

function wd_check_no()
	Say("Ta luôn nhớ về sư phụ! Ông ấy không biết có khỏe không!?",2,"Nhờ sư huynh đưa ta về núi!/return_yes","Sư phụ là người đáng kính!/return_no")
end

function check_WDtask()
	if (nt_getTask(5) == 30*256+50) then		-- 任务变量错误
		if (GetFaction() == "wudang") then		-- 未出师重做所有任务
			nt_setTask(5,10*256)
			Say("Dữ liệu của ngươi có chút sai sót! Ngươi hãy chịu khó thực hiện lại nhiệm vụ cấp 10 nhé!",1,"Xin đa tạ /no")
		elseif (HaveMagic(164) >= 0) then			-- 已出师(学会了“剥及而复”并且不在门派中)的设为正常出师
			nt_setTask(5,70*256)
			Say("Dữ liệu của ngươi có chút sai sót! Ta đã giúp ngươi chỉnh sửa! Hiện giờ ngươi đã xuất sư!",1,"Xin đa tạ /no")
		else										-- 其它设为未入武当派
			nt_setTask(5,0)
			Say("Dữ liệu của ngươi có chút sai sót! Bây giờ ngươi đang trong tình trạng chưa gia nhập môn phái",1,"Xin đa tạ /no")
		end
	end
end

function Uworld1000_jiaoyuwudang()
	nt_setTask(1000,260)
	Msg2Player("Đệ tử tiếp dẫn Võ Đang bảo bạn đã là đệ tử của môn pahí, có thể trực tiếp đi gặp Long Ngũ nói chuyện.")
end



function no()
end;
